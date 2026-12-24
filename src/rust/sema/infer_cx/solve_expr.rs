//! Expression-level constraint collection and solving built on `InferCx`.
//!
//! Provides two language-level inference drivers:
//! 1. `solve_generic_call_tree`: builds and solves an HM + trait-obligation
//!    constraint graph over nested generic calls, tuples, closures, and RPITs.
//! 2. `solve_local_binding_ty`: infers an incomplete `let` binding type
//!    (untyped numeric literals, empty/partial generic constructors, `vec![...]`)
//!    from downstream statements using real signatures, aliases, and traits.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::token::FloatSuffix;
use crate::rust::types::*;

use super::super::body::BodyChecker;
use super::super::generics::{GenericTypeId, GenericTypeKind, MonoArg};
use super::super::{FnId, FnSig};
use super::callee::SolvedCallee;
use super::queries::expr_mentions_env;
use super::solve_body::{FnScope, Stalled};
use super::traits::{Obligation, TraitPredicate};
use super::{InferArg, InferConst, InferCx, InferSubst, InferTy, InferTyId};

pub(crate) type ExprKey = usize;

/// The types of the local variables in scope.
pub(super) type Env = BTreeMap<String, InferTyId>;

#[inline]
pub(crate) fn expr_key(expr: &Expr) -> ExprKey {
    (expr as *const Expr) as usize
}

#[inline]
pub(crate) fn pat_key(pat: &Pat) -> ExprKey {
    (pat as *const Pat) as usize
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SolvedExprHint {
    pub span: Span,
    pub expected_ty: Option<TypeId>,
    pub expected_closure_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
    pub generic_types: BTreeMap<String, TypeId>,
    pub generic_consts: BTreeMap<String, (i128, TypeId)>,
    /// The arguments of the called function's own parameters, by position: a trait and its
    /// impl can name them differently.
    pub fn_args: Vec<Option<MonoArg>>,
    /// The function that a path or a call names.
    pub callee: Option<SolvedCallee>,
}

pub(crate) type SolvedCallMap = BTreeMap<ExprKey, SolvedExprHint>;

/// Derive an expected closure signature `(params, Option<ret>)` for a function
/// returning an RPIT `impl Trait<Args...>` when that trait (or a supertrait)
/// has a unique callable blanket impl `impl<..., F: Fn*(P...) -> R> Trait<...> for F`.
pub(in crate::rust::sema) fn derive_rpit_closure_hint(
    sema: &mut crate::rust::sema::Sema,
    ret_te: &TypeExpr,
    mod_id: usize,
    self_ty: Option<TypeId>,
    span: Span,
) -> Option<(Vec<TypeId>, Option<TypeId>)> {
    let mut cx = InferCx::new();
    let self_inf = self_ty.map(|st| cx.concrete(st));
    let rpit_ty = cx.lower_type_expr(sema, ret_te, mod_id, self_inf, &InferSubst::default());
    let (bounds, fn_sig) = match cx.node(rpit_ty).clone() {
        InferTy::Opaque { bounds, fn_sig, .. } => (bounds, fn_sig),
        _ => return None,
    };
    if let Some((ps, r)) = fn_sig {
        let sig_id = cx.alloc(InferTy::FnSig {
            params: ps,
            ret: r,
            ptr: None,
        });
        return cx.materialize_fn_sig(sema, sig_id, span);
    }
    sema.sync_trait_impl_index();
    let mut all_bounds = bounds.clone();
    for b in &bounds {
        cx.expand_bound_supertraits(sema, b, &mut all_bounds);
    }
    for b in &all_bounds {
        let mut arities: Vec<usize> = Vec::new();
        if let Some(blankets) = sema.trait_fn_bound_blanket_impls.get(&b.trait_id) {
            for &imp_idx in blankets {
                let block = &sema.trait_impls[imp_idx].block;
                for gp in &block.generics {
                    if let GenericParam::Type(tp) = gp
                        && let Some(fb) = &tp.fn_bound
                        && !arities.contains(&fb.params.len())
                    {
                        arities.push(fb.params.len());
                    }
                }
                for (_, bp, bargs) in &block.where_trait_bounds {
                    if bp.len() == 1
                        && bp[0] == "__fn_bound"
                        && let Some(GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::ImplFn(fb),
                            ..
                        })) = bargs.first()
                        && !arities.contains(&fb.params.len())
                    {
                        arities.push(fb.params.len());
                    }
                }
            }
        }
        for arity in arities {
            let snap = cx.snapshot();
            let ps: Vec<InferTyId> = (0..arity).map(|_| cx.fresh_ty_var()).collect();
            let r = cx.fresh_ty_var();
            let fn_ty = cx.alloc(InferTy::FnSig {
                params: ps,
                ret: r,
                ptr: None,
            });
            cx.register(Obligation::Trait(TraitPredicate {
                self_ty: fn_ty,
                trait_id: b.trait_id,
                args: b.args.clone(),
                assoc_eqs: b.assoc_eqs.clone(),
            }));
            cx.solve_obligations(sema);
            if let Some(sig) = cx.materialize_fn_sig(sema, fn_ty, span) {
                return Some(sig);
            }
            cx.rollback(snap);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(in crate::rust::sema) fn solve_generic_call_tree(
    bc: &mut BodyChecker<'_>,
    root_expr: &Expr,
    expected_ty: Option<TypeId>,
    expected_closure_sig: Option<&(Vec<TypeId>, Option<TypeId>)>,
    expected_try_ok: Option<TypeId>,
    expected_try_err: Option<TypeId>,
    expected_rpit_te: Option<(&TypeExpr, usize)>,
    expected_partial_te: Option<(&TypeExpr, usize)>,
) -> SolvedCallMap {
    let mut solver = LocalConstraintSolver::new(bc);
    solver.record_spans = true;
    let env = BTreeMap::new();
    let root_ty = solver.lower_value_expr(root_expr, &env);
    if let Some(et) = expected_ty
        && !solver.bc.sema.types.is_unsized(et)
    {
        let root_has_var = solver.cx.has_unresolved_var(root_ty);
        let prev_conflict = solver.had_conflict;
        let snap = solver.cx.snapshot();
        let et_id = solver.cx.concrete(et);
        solver.unify_arg_with_param(root_ty, et_id);
        if !root_has_var && !prev_conflict && solver.had_conflict {
            solver.cx.rollback(snap);
            solver.had_conflict = false;
        }
    }
    if let Some((ps, ret_opt)) = expected_closure_sig {
        let ips: Vec<InferTyId> = ps.iter().map(|&p| solver.cx.concrete(p)).collect();
        let ir = match ret_opt {
            Some(r) => solver.cx.concrete(*r),
            None => solver.cx.fresh_ty_var(),
        };
        let sig_id = solver.cx.alloc(InferTy::FnSig {
            params: ips,
            ret: ir,
            ptr: None,
        });
        let _ = solver.cx.unify(solver.bc.sema, root_ty, sig_id);
    }
    if let Some((rpit_te, rpit_mod)) = expected_rpit_te {
        let cur_self = solver.bc.self_ty.map(|st| solver.cx.concrete(st));
        let rpit_inf = solver.cx.lower_type_expr(
            solver.bc.sema,
            rpit_te,
            rpit_mod,
            cur_self,
            &InferSubst::default(),
        );
        if let InferTy::Opaque { bounds, fn_sig, .. } = solver.cx.node(rpit_inf).clone() {
            solver.constrain_by_opaque(root_ty, &bounds, fn_sig.as_ref());
        } else {
            let _ = solver.cx.unify(solver.bc.sema, root_ty, rpit_inf);
        }
    }
    if let Some((part_te, part_mod)) = expected_partial_te {
        let cur_self = solver.bc.self_ty.map(|st| solver.cx.concrete(st));
        let part_inf = solver.cx.lower_type_expr(
            solver.bc.sema,
            part_te,
            part_mod,
            cur_self,
            &InferSubst::default(),
        );
        let _ = solver.cx.unify(solver.bc.sema, root_ty, part_inf);
    }
    if let Some(ok_ty) = expected_try_ok
        && !solver.bc.sema.types.is_unsized(ok_ty)
    {
        let ok_id = solver.cx.concrete(ok_ty);
        solver.cx.solve_obligations(solver.bc.sema);
        if let Some(ok_inf) = solver.unwrap_try_ok_infer_ty(root_ty) {
            solver.unify_arg_with_param(ok_inf, ok_id);
        } else if let Some(try_tid) = solver.bc.sema.core_trait_id("ops", "Try") {
            solver.cx.register(Obligation::Projection {
                target: ok_id,
                self_ty: root_ty,
                trait_id: Some(try_tid),
                trait_args: Vec::new(),
                assoc: String::from("Output"),
            });
        }
    }
    if let Some(err_ty) = expected_try_err
        && !solver.bc.sema.types.is_unsized(err_ty)
    {
        solver.constrain_try_err(root_ty, err_ty);
    }
    solver.solve_worklist();
    solver.apply_call_subst_numeric_fallback(&[root_ty]);
    solver.finalize_call_map()
}

/// Solves nested generic call / method / closure hints inside a `let pat = init;`
/// initializer from downstream uses in `rem` / `tail` -- works even when the
/// binding itself has an opaque `impl Trait` type that cannot materialize as a
/// single concrete `TypeId`.
#[allow(clippy::too_many_arguments)]
pub(in crate::rust::sema) fn solve_local_binding_call_hints(
    bc: &mut BodyChecker<'_>,
    pat: &Pat,
    init: &Expr,
    rem: &[Stmt],
    tail: Option<&Expr>,
    block_expected: Option<TypeId>,
    partial_ann: Option<&TypeExpr>,
) -> SolvedCallMap {
    let mut solver = LocalConstraintSolver::new(bc);
    solver.record_spans = true;
    let empty_env = BTreeMap::new();
    let init_ty = solver.lower_value_expr(init, &empty_env);
    solver.cx.solve_obligations(solver.bc.sema);
    if let Some(ann_te) = partial_ann {
        let cur_self = solver.bc.self_ty.map(|st| solver.cx.concrete(st));
        let ann_ty = solver.cx.lower_type_expr(
            solver.bc.sema,
            ann_te,
            solver.bc.mod_id,
            cur_self,
            &InferSubst::default(),
        );
        let _ = solver.cx.unify(solver.bc.sema, init_ty, ann_ty);
    }
    if solver.expr_tys.is_empty()
        && solver.call_substs.is_empty()
        && solver.deferred_closures.is_empty()
    {
        return SolvedCallMap::new();
    }
    if !solver.cx.has_unresolved_var(init_ty) {
        solver.record_spans = false;
        solver.solve_worklist();
        solver.apply_call_subst_numeric_fallback(&[init_ty]);
        return solver.finalize_call_map();
    }
    let mut env = BTreeMap::new();
    solver.bind_pat_into_env(pat, init_ty, &mut env);
    if env.is_empty() {
        return SolvedCallMap::new();
    }
    solver.record_spans = false;
    let mut tracked: BTreeSet<String> = env.keys().cloned().collect();
    solver.collect_stmt_constraints(rem, tail, block_expected, &mut env, &mut tracked, 0);
    solver.solve_worklist();
    let mut escaping_roots: Vec<InferTyId> = Vec::with_capacity(1 + env.len());
    escaping_roots.push(init_ty);
    escaping_roots.extend(env.values().copied());
    solver.apply_call_subst_numeric_fallback(&escaping_roots);
    solver.finalize_call_map()
}

/// Solves a local closure binding's parameter and return types from both its
/// downstream call sites (including equality / container contexts) and its body.
pub(in crate::rust::sema) fn solve_local_closure_sig(
    bc: &mut BodyChecker<'_>,
    name: &str,
    init: &Expr,
    rem: &[Stmt],
    tail: Option<&Expr>,
    block_expected: Option<TypeId>,
) -> Option<(Vec<TypeId>, Option<TypeId>)> {
    let mut solver = LocalConstraintSolver::new(bc);
    let empty_env = BTreeMap::new();
    let cl_ty = solver.lower_value_expr(init, &empty_env);
    let mut env = BTreeMap::new();
    env.insert(String::from(name), cl_ty);
    let mut tracked = BTreeSet::new();
    tracked.insert(String::from(name));
    solver.collect_stmt_constraints(rem, tail, block_expected, &mut env, &mut tracked, 0);
    solver.solve_worklist();
    solver.verify_deref_checks();
    if solver.had_conflict {
        return None;
    }
    if let Some(sig) = solver
        .cx
        .materialize_fn_sig(solver.bc.sema, cl_ty, init.span)
    {
        return Some(sig);
    }
    let no_escape = BTreeSet::new();
    solver
        .cx
        .apply_scoped_numeric_fallback(solver.bc.sema, &no_escape);
    solver.cx.solve_obligations(solver.bc.sema);
    solver
        .cx
        .materialize_fn_sig(solver.bc.sema, cl_ty, init.span)
}

/// Solves nested generic call / closure / untyped-literal hints inside a
/// `for pat in iter { body }` iterator expression from uses of `pat` in `body`.
pub(in crate::rust::sema) fn solve_for_iter_call_hints(
    bc: &mut BodyChecker<'_>,
    pat: &Pat,
    iter: &Expr,
    body: &Block,
) -> SolvedCallMap {
    let mut solver = LocalConstraintSolver::new(bc);
    solver.record_spans = true;
    let empty_env = BTreeMap::new();
    let iter_ty = solver.lower_value_expr(iter, &empty_env);
    solver.solve_worklist();
    if solver.expr_tys.is_empty() && solver.call_substs.is_empty() {
        return SolvedCallMap::new();
    }
    let iter_res = solver.cx.resolve_shallow(iter_ty);
    let elem_ty = match solver.cx.node(iter_res).clone() {
        InferTy::Array { elem, .. } | InferTy::Slice(elem) => Some(elem),
        InferTy::Ref { mutable, inner } => {
            let ir = solver.cx.resolve_shallow(inner);
            match solver.cx.node(ir).clone() {
                InferTy::Array { elem, .. } | InferTy::Slice(elem) => {
                    Some(solver.cx.alloc(InferTy::Ref {
                        mutable,
                        inner: elem,
                    }))
                }
                _ => None,
            }
        }
        InferTy::Adt { gid, args }
            if Some(solver.bc.sema.unwrap_generic_type_alias(gid))
                == solver.bc.sema.core_vec_gid()
                && let Some(InferArg::Type(el)) = args.first().copied() =>
        {
            Some(el)
        }
        _ => {
            let mut solved_item = None;
            if let Some(ii_tid) = solver.bc.sema.core_trait_id("iter", "IntoIterator") {
                let snap = solver.cx.snapshot();
                let item_v = solver.cx.fresh_ty_var();
                solver.cx.register(Obligation::Projection {
                    target: item_v,
                    self_ty: iter_ty,
                    trait_id: Some(ii_tid),
                    trait_args: Vec::new(),
                    assoc: String::from("Item"),
                });
                solver.cx.solve_obligations(solver.bc.sema);
                if solver.cx.resolve_shallow(item_v) != item_v {
                    solved_item = Some(solver.cx.resolve_shallow(item_v));
                } else {
                    solver.cx.rollback(snap);
                }
            }
            if solved_item.is_none()
                && let Some(it_tid) = solver.bc.sema.core_trait_id("iter", "Iterator")
            {
                let item_v = solver.cx.fresh_ty_var();
                solver.cx.register(Obligation::Projection {
                    target: item_v,
                    self_ty: iter_ty,
                    trait_id: Some(it_tid),
                    trait_args: Vec::new(),
                    assoc: String::from("Item"),
                });
                solver.cx.solve_obligations(solver.bc.sema);
                solved_item = Some(solver.cx.resolve_shallow(item_v));
            }
            solved_item
        }
    };
    let Some(et) = elem_ty else {
        return SolvedCallMap::new();
    };
    if !solver.cx.has_unresolved_var(et) {
        return SolvedCallMap::new();
    }
    solver.record_spans = false;
    let mut env = BTreeMap::new();
    solver.bind_pat_into_env(pat, et, &mut env);
    if env.is_empty() {
        return SolvedCallMap::new();
    }
    let mut tracked: BTreeSet<String> = env.keys().cloned().collect();
    solver.collect_stmt_constraints(
        &body.stmts,
        body.tail.as_deref(),
        None,
        &mut env,
        &mut tracked,
        0,
    );
    solver.solve_worklist();
    let no_escape = BTreeSet::new();
    solver
        .cx
        .apply_scoped_numeric_fallback(solver.bc.sema, &no_escape);
    solver.cx.solve_obligations(solver.bc.sema);
    solver.finalize_call_map()
}

/// Solves nested generic call / RPIT / untyped-literal hints inside an
/// `if let pat = scrutinee { then_blk }` scrutinee from uses of `pat` in `then_blk`.
pub(in crate::rust::sema) fn solve_if_let_call_hints(
    bc: &mut BodyChecker<'_>,
    pat: &Pat,
    scrutinee: &Expr,
    then_blk: &Block,
) -> SolvedCallMap {
    let mut solver = LocalConstraintSolver::new(bc);
    solver.record_spans = true;
    let empty_env = BTreeMap::new();
    let scrut_ty = solver.lower_value_expr(scrutinee, &empty_env);
    solver.solve_worklist();
    if (solver.expr_tys.is_empty() && solver.call_substs.is_empty())
        || !solver.cx.has_unresolved_var(scrut_ty)
    {
        return SolvedCallMap::new();
    }
    solver.record_spans = false;
    let mut env = BTreeMap::new();
    solver.bind_pat_into_env(pat, scrut_ty, &mut env);
    if env.is_empty() {
        return SolvedCallMap::new();
    }
    let mut tracked: BTreeSet<String> = env.keys().cloned().collect();
    solver.collect_stmt_constraints(
        &then_blk.stmts,
        then_blk.tail.as_deref(),
        None,
        &mut env,
        &mut tracked,
        0,
    );
    solver.solve_worklist();
    solver.finalize_call_map()
}

/// Solves nested generic call / method / fn-item hints inside a `match scrutinee { arms }`
/// scrutinee from how arm pattern bindings are constrained inside the arm bodies.
pub(in crate::rust::sema) fn solve_match_scrutinee_call_hints(
    bc: &mut BodyChecker<'_>,
    scrutinee: &Expr,
    arms: &[MatchArm],
) -> SolvedCallMap {
    let mut solver = LocalConstraintSolver::new(bc);
    solver.record_spans = true;
    let empty_env = BTreeMap::new();
    let scrut_ty = solver.lower_value_expr(scrutinee, &empty_env);
    solver.solve_worklist();
    if (solver.expr_tys.is_empty() && solver.call_substs.is_empty())
        || !solver.cx.has_unresolved_var(scrut_ty)
    {
        return SolvedCallMap::new();
    }
    solver.record_spans = false;
    for arm in arms {
        let mut arm_env = BTreeMap::new();
        solver.bind_pat_into_env(&arm.pat, scrut_ty, &mut arm_env);
        if arm_env.is_empty() {
            continue;
        }
        let tracked: BTreeSet<String> = arm_env.keys().cloned().collect();
        if let Some(g) = &arm.guard {
            solver.collect_expr_constraints(g, &mut arm_env, &tracked, 0);
        }
        solver.collect_expr_constraints(&arm.body, &mut arm_env, &tracked, 0);
    }
    solver.solve_worklist();
    solver.finalize_call_map()
}

/// Infers an incomplete `let` binding type (such as `vec![0]`, `Vec::new()`,
/// `MyMap::new()`, `vec![Point2D::new(x, y)]`, `None`, `[0; N]`) from downstream
/// statements using real function/method/trait signatures and alias expansion.
#[allow(clippy::too_many_arguments)]
pub(in crate::rust::sema) fn solve_local_binding_ty(
    bc: &mut BodyChecker<'_>,
    name: &str,
    by_ref_mut: Option<bool>,
    init: &Expr,
    rem: &[Stmt],
    tail: Option<&Expr>,
    block_expected: Option<TypeId>,
    partial_ann: Option<&TypeExpr>,
    allow_numeric_fallback: bool,
) -> Option<TypeId> {
    let mut solver = LocalConstraintSolver::new(bc);
    let var_ty = solver.lower_incomplete_init(init)?;
    if let Some(ann_te) = partial_ann {
        let cur_self = solver.bc.self_ty.map(|st| solver.cx.concrete(st));
        let ann_ty = solver.cx.lower_type_expr(
            solver.bc.sema,
            ann_te,
            solver.bc.mod_id,
            cur_self,
            &InferSubst::default(),
        );
        let _ = solver.cx.unify(solver.bc.sema, var_ty, ann_ty);
    }
    let bound_ty = match by_ref_mut {
        Some(mutable) => solver.cx.alloc(InferTy::Ref {
            mutable,
            inner: var_ty,
        }),
        None => var_ty,
    };
    let mut env: BTreeMap<String, InferTyId> = BTreeMap::new();
    env.insert(String::from(name), bound_ty);
    let mut tracked = BTreeSet::new();
    tracked.insert(String::from(name));
    solver.collect_stmt_constraints(rem, tail, block_expected, &mut env, &mut tracked, 0);
    solver.solve_worklist();
    solver.verify_deref_checks();
    if solver.had_conflict {
        return None;
    }
    let exact = solver
        .cx
        .materialize_final(solver.bc.sema, var_ty, init.span);
    if exact.is_some() || !allow_numeric_fallback {
        return exact;
    }
    solver.cx.apply_numeric_fallback();
    solver.cx.solve_obligations(solver.bc.sema);
    solver
        .cx
        .materialize_final(solver.bc.sema, var_ty, init.span)
}

/// Infers the common element type of an array literal `[e0, e1, ...]` by unifying
/// all element expressions in `InferCx` (e.g. `[("a", None), ("b", Some(1u16))]`).
pub(in crate::rust::sema) fn solve_array_elem_ty(
    bc: &mut BodyChecker<'_>,
    array_expr: &Expr,
    span: Span,
) -> Option<TypeId> {
    let mut solver = LocalConstraintSolver::new(bc);
    let env = BTreeMap::new();
    let arr_ty = solver.lower_value_expr(array_expr, &env);
    solver.solve_worklist();
    if solver.had_conflict {
        return None;
    }
    let res = solver.cx.resolve_shallow(arr_ty);
    let InferTy::Array { elem, .. } = *solver.cx.node(res) else {
        return None;
    };
    solver.cx.materialize_final(solver.bc.sema, elem, span)
}

/// Infers the yielded item type of an arbitrary iterator expression (`iter_expr`)
/// by lowering it through `InferCx` (supporting inherent/trait methods, RPIT
/// `impl Iterator<Item = ...>`, and generic wrappers) and projecting
/// `Iterator::Item` / `IntoIterator::Item`.
pub(in crate::rust::sema) fn solve_iter_elem_ty(
    bc: &mut BodyChecker<'_>,
    iter_expr: &Expr,
    span: Span,
) -> Option<TypeId> {
    let mut solver = LocalConstraintSolver::new(bc);
    let env = BTreeMap::new();
    let iter_ty = solver.lower_value_expr(iter_expr, &env);
    solver.solve_worklist();
    for tname in ["Iterator", "IntoIterator"] {
        let Some(tid) = solver.bc.sema.core_trait_id("iter", tname) else {
            continue;
        };
        let snap = solver.cx.snapshot();
        let item_v = solver.cx.fresh_ty_var();
        solver.cx.register(Obligation::Projection {
            target: item_v,
            self_ty: iter_ty,
            trait_id: Some(tid),
            trait_args: Vec::new(),
            assoc: String::from("Item"),
        });
        solver.cx.solve_obligations(solver.bc.sema);
        if let Some(ct) = solver.cx.materialize(solver.bc.sema, item_v, span) {
            return Some(ct);
        }
        solver.cx.rollback(snap);
    }
    None
}

/// Infers an incomplete tuple-destructuring `let (a, b, ...) = gfn(...)` binding
/// type from downstream uses across method chains, derefs, trait methods,
/// closures, and unsizing coercions (e.g. `Box::new(closure)` -> `Box<dyn Fn...>`).
pub(in crate::rust::sema) fn solve_tuple_binding_ty(
    bc: &mut BodyChecker<'_>,
    pat: &Pat,
    init: &Expr,
    rem: &[Stmt],
    tail: Option<&Expr>,
    block_expected: Option<TypeId>,
) -> Option<TypeId> {
    let mut solver = LocalConstraintSolver::new(bc);
    let ret_ty = solver.lower_incomplete_call_ret(init)?;
    let mut env: BTreeMap<String, InferTyId> = BTreeMap::new();
    solver.bind_pat_into_env(pat, ret_ty, &mut env);
    if env.is_empty() {
        return None;
    }
    let mut tracked: BTreeSet<String> = env.keys().cloned().collect();
    solver.collect_stmt_constraints(rem, tail, block_expected, &mut env, &mut tracked, 0);
    solver.solve_worklist();
    solver.cx.materialize(solver.bc.sema, ret_ty, init.span)
}

/// Outcome of solving a method call's receiver against an outer expected type
/// or `?` `Try::Output` constraint.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::rust::sema) struct SolvedMethodRecv {
    pub recv_ty: Option<TypeId>,
    pub recv_try_ok: Option<TypeId>,
}

/// Infers a concrete expected receiver type (or its `Try::Output` ok type when
/// the error type remains unconstrained) for `receiver.method(args)` when the
/// outer expression carries an `expected` type.
pub(in crate::rust::sema) fn solve_method_recv_expected(
    bc: &mut BodyChecker<'_>,
    receiver: &Expr,
    method: &str,
    ty_args: &[GenericArg],
    args: &[Expr],
    expected: TypeId,
    span: Span,
) -> SolvedMethodRecv {
    let mut solver = LocalConstraintSolver::new(bc);
    let env = BTreeMap::new();
    let recv_ty_inf = solver.lower_value_expr(receiver, &env);
    if !solver.cx.has_unresolved_var(recv_ty_inf) {
        return SolvedMethodRecv::default();
    }
    let Some(ret_ty) = solver.unify_method_call(recv_ty_inf, method, ty_args, args, &env, 0, span)
    else {
        return SolvedMethodRecv::default();
    };
    let exp_id = solver.cx.concrete(expected);
    if solver.cx.unify(solver.bc.sema, ret_ty, exp_id).is_err() {
        return SolvedMethodRecv::default();
    }
    solver.solve_worklist();
    let recv_ty = solver
        .cx
        .materialize(solver.bc.sema, recv_ty_inf, receiver.span);
    let recv_try_ok = if recv_ty.is_none() {
        solver
            .unwrap_try_ok_infer_ty(recv_ty_inf)
            .and_then(|ok| solver.cx.materialize(solver.bc.sema, ok, receiver.span))
    } else {
        None
    };
    SolvedMethodRecv {
        recv_ty,
        recv_try_ok,
    }
}

/// Infers a concrete expected receiver type (or its `Try::Output` ok type when
/// the error type remains unconstrained) for `receiver.method(args)` when the
/// outer expression carries a `try_ok` hint (from an enclosing `?` operator),
/// unifying the `Try::Output` (`Result::Ok` / `Option::Some`) of the method's
/// return type against `try_ok`.
pub(in crate::rust::sema) fn solve_method_recv_try_ok(
    bc: &mut BodyChecker<'_>,
    receiver: &Expr,
    method: &str,
    ty_args: &[GenericArg],
    args: &[Expr],
    try_ok: TypeId,
    span: Span,
) -> SolvedMethodRecv {
    let mut solver = LocalConstraintSolver::new(bc);
    let env = BTreeMap::new();
    let recv_ty_inf = solver.lower_value_expr(receiver, &env);
    if !solver.cx.has_unresolved_var(recv_ty_inf) {
        return SolvedMethodRecv::default();
    }
    let Some(ret_ty) = solver.unify_method_call(recv_ty_inf, method, ty_args, args, &env, 0, span)
    else {
        return SolvedMethodRecv::default();
    };
    solver.solve_worklist();
    let Some(ok_ty) = solver.unwrap_try_ok_infer_ty(ret_ty) else {
        return SolvedMethodRecv::default();
    };
    let exp_id = solver.cx.concrete(try_ok);
    if solver.cx.unify(solver.bc.sema, ok_ty, exp_id).is_err() {
        return SolvedMethodRecv::default();
    }
    solver.solve_worklist();
    let recv_ty = solver
        .cx
        .materialize(solver.bc.sema, recv_ty_inf, receiver.span);
    let recv_try_ok = if recv_ty.is_none() {
        solver
            .unwrap_try_ok_infer_ty(recv_ty_inf)
            .and_then(|ok| solver.cx.materialize(solver.bc.sema, ok, receiver.span))
    } else {
        None
    };
    SolvedMethodRecv {
        recv_ty,
        recv_try_ok,
    }
}

/// The local that holds the vector in the expansion of `vec!`, whose names are reserved.
pub(super) fn vec_macro_buffer(block: &Block) -> Option<&str> {
    match &block.tail.as_deref()?.kind {
        ExprKind::Path { segs, args } if args.is_empty() => match segs.as_slice() {
            [name] if matches!(name.as_str(), "__vec_lit" | "__vec_buf") => Some(name),
            _ => None,
        },
        _ => None,
    }
}

fn is_vec_macro_block(e: &Expr) -> Option<&Block> {
    match &e.kind {
        ExprKind::Block { block, .. } if vec_macro_buffer(block).is_some() => Some(block),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SelfMatchMode {
    ByValue,
    SharedRef,
    AnyRef,
}

pub(super) fn self_param_ok(fdecl: &FnDecl, mode: SelfMatchMode) -> bool {
    match fdecl.params.first() {
        Some(FnParam::SelfParam { is_ref, is_mut, .. }) => match mode {
            SelfMatchMode::ByValue => !*is_ref,
            SelfMatchMode::SharedRef => *is_ref && !*is_mut,
            SelfMatchMode::AnyRef => *is_ref,
        },
        _ => false,
    }
}

type DeferredClosure<'a> = (
    Vec<InferTyId>,
    &'a [ClosureParam],
    BTreeMap<String, InferTyId>,
    InferTyId,
    &'a Expr,
    bool,
);

pub(super) struct LocalConstraintSolver<'a, 'b> {
    pub(super) bc: &'a mut BodyChecker<'b>,
    pub(super) cx: InferCx,
    deferred_closures: Vec<DeferredClosure<'a>>,
    pub(super) visited_closures: BTreeSet<ExprKey>,
    record_spans: bool,
    pub(super) had_conflict: bool,
    pub(super) deref_checks: Vec<(InferTyId, InferTyId)>,
    pub(super) try_err_constraints: Vec<(InferTyId, InferTyId)>,
    pub(super) current_fn_ret: Option<InferTyId>,
    expr_tys: Vec<(ExprKey, Span, InferTyId)>,
    call_substs: Vec<(ExprKey, Span, InferSubst)>,
    call_args: Vec<(ExprKey, Span, Vec<Option<InferArg>>)>,
    /// The functions that paths and method calls name, recorded for a whole body.
    pub(super) callees: BTreeMap<ExprKey, SolvedCallee>,
    pub(super) budget: usize,
    /// Set when a whole body is solved; the fields below are used only then.
    pub(super) whole_body: bool,
    pub(super) depth: u32,
    pub(super) fn_scope: FnScope,
    pub(super) stalled: Vec<Stalled<'a>>,
    /// References to a sized variable that must coerce to a reference to an unsized type.
    pub(super) open_coercions: Vec<(InferTyId, InferTyId)>,
    /// Operand and target types of casts.
    pub(super) casts: Vec<(InferTyId, InferTyId)>,
}

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    pub(super) fn new(bc: &'a mut BodyChecker<'b>) -> Self {
        Self {
            bc,
            cx: InferCx::new(),
            deferred_closures: Vec::new(),
            visited_closures: BTreeSet::new(),
            record_spans: false,
            had_conflict: false,
            deref_checks: Vec::new(),
            try_err_constraints: Vec::new(),
            current_fn_ret: None,
            expr_tys: Vec::new(),
            call_substs: Vec::new(),
            call_args: Vec::new(),
            callees: BTreeMap::new(),
            budget: 4096,
            whole_body: false,
            depth: 0,
            fn_scope: FnScope::default(),
            stalled: Vec::new(),
            open_coercions: Vec::new(),
            casts: Vec::new(),
        }
    }

    /// Prepares to solve a whole body: each expression has one type and all are recorded.
    pub(super) fn start_whole_body(&mut self) {
        self.whole_body = true;
        self.record_spans = true;
        self.budget = usize::MAX;
    }

    pub(super) fn lower_fn_sig_ret(&mut self, fid: FnId, sig: &FnSig) -> InferTyId {
        if !sig.needs_rpit_body {
            return self.cx.concrete(sig.ret);
        }
        if let Some(pf) = self.bc.sema.pending_rpit_fns.get(&fid).cloned()
            && let Some(rte) = pf.decl.ret.as_ref()
        {
            let pf_self = pf.self_ty.map(|st| self.cx.concrete(st));
            return self.cx.lower_type_expr(
                self.bc.sema,
                rte,
                pf.mod_id,
                pf_self,
                &InferSubst::default(),
            );
        }
        self.cx.fresh_ty_var()
    }

    pub(super) fn record_expr(&mut self, key: ExprKey, span: Span, ty: InferTyId) -> InferTyId {
        if self.record_spans && key != 0 {
            self.expr_tys.push((key, span, ty));
        }
        ty
    }

    pub(super) fn record_subst(&mut self, key: ExprKey, span: Span, subst: InferSubst) {
        if self.record_spans && key != 0 && (!subst.types.is_empty() || !subst.consts.is_empty()) {
            self.call_substs.push((key, span, subst));
        }
    }

    /// Records the type arguments of a call; `generics` are the parameters of the function.
    pub(super) fn record_call(
        &mut self,
        key: ExprKey,
        span: Span,
        subst: InferSubst,
        generics: &[GenericParam],
    ) {
        if self.record_spans && key != 0 && !generics.is_empty() {
            let args = generics
                .iter()
                .map(|gp| match gp {
                    GenericParam::Type(tp) => {
                        subst.types.get(&tp.name).copied().map(InferArg::Type)
                    }
                    GenericParam::Const(cp) => {
                        subst.consts.get(&cp.name).copied().map(InferArg::Const)
                    }
                })
                .collect();
            self.call_args.push((key, span, args));
        }
        self.record_subst(key, span, subst);
    }

    pub(super) fn constrain_by_opaque(
        &mut self,
        actual: InferTyId,
        bounds: &[TraitPredicate],
        fn_sig: Option<&(Vec<InferTyId>, InferTyId)>,
    ) {
        for b in bounds {
            self.cx.register(Obligation::Trait(TraitPredicate {
                self_ty: actual,
                trait_id: b.trait_id,
                args: b.args.clone(),
                assoc_eqs: b.assoc_eqs.clone(),
            }));
        }
        if let Some((ps, r)) = fn_sig {
            let sig_id = self.cx.alloc(InferTy::FnSig {
                params: ps.clone(),
                ret: *r,
                ptr: None,
            });
            if self.cx.unify(self.bc.sema, actual, sig_id).is_err() {
                self.had_conflict = true;
            }
        }
    }

    fn apply_call_subst_numeric_fallback(&mut self, escaping_roots: &[InferTyId]) {
        if self.had_conflict {
            return;
        }
        let needs_fb = self
            .call_substs
            .iter()
            .any(|(_, _, s)| s.types.values().any(|&t| self.cx.has_unresolved_var(t)));
        if needs_fb {
            let mut escaping = BTreeSet::new();
            for &r in escaping_roots {
                self.cx.collect_unresolved_ty_vars(r, &mut escaping);
            }
            self.cx
                .apply_scoped_numeric_fallback(self.bc.sema, &escaping);
            self.cx.solve_obligations(self.bc.sema);
        }
    }

    fn verify_deref_checks(&mut self) {
        if !self.had_conflict && !self.deref_checks.is_empty() {
            let checks = core::mem::take(&mut self.deref_checks);
            for (a_in, p_in) in checks {
                if self.cx.has_unresolved_var(a_in) || self.cx.has_unresolved_var(p_in) {
                    continue;
                }
                let Some(a_ct) = self.cx.materialize(self.bc.sema, a_in, Span::DUMMY) else {
                    continue;
                };
                let Some(p_ct) = self.cx.materialize(self.bc.sema, p_in, Span::DUMMY) else {
                    continue;
                };
                if a_ct == p_ct {
                    continue;
                }
                let mut cur = a_ct;
                let mut ok = false;
                for _ in 0..6 {
                    if matches!(
                        (self.bc.sema.types.get(cur), self.bc.sema.types.get(p_ct)),
                        (TypeKind::Array { elem: ae, .. }, TypeKind::Slice(pe)) if ae == pe
                    ) {
                        ok = true;
                        break;
                    }
                    if let Some(next_id) = self.step_concrete_deref(cur)
                        && let InferTy::Concrete(next_ct) = *self.cx.node(next_id)
                    {
                        if next_ct == p_ct {
                            ok = true;
                            break;
                        }
                        cur = next_ct;
                    } else {
                        break;
                    }
                }
                if !ok {
                    self.had_conflict = true;
                    break;
                }
            }
        }
    }

    pub(super) fn finalize_call_map(mut self) -> SolvedCallMap {
        self.verify_deref_checks();
        // The body checker reports the conflict of a whole body where it is.
        if self.had_conflict && !self.whole_body {
            return SolvedCallMap::new();
        }
        let mut out = SolvedCallMap::new();
        let recorded_exprs = core::mem::take(&mut self.expr_tys);
        for (ekey, sp, ty_id) in recorded_exprs {
            let exp_ty = self
                .cx
                .materialize_final(self.bc.sema, ty_id, sp)
                .filter(|&ct| !self.bc.sema.types.is_unsized(ct));
            let exp_csig = self.cx.materialize_fn_sig(self.bc.sema, ty_id, sp);
            if exp_ty.is_some() || exp_csig.is_some() {
                out.entry(ekey)
                    .and_modify(|h| {
                        if h.span == Span::DUMMY {
                            h.span = sp;
                        }
                        if h.expected_ty.is_none() {
                            h.expected_ty = exp_ty;
                        }
                        if h.expected_closure_sig.is_none() {
                            h.expected_closure_sig = exp_csig.clone();
                        }
                    })
                    .or_insert(SolvedExprHint {
                        span: sp,
                        expected_ty: exp_ty,
                        expected_closure_sig: exp_csig,
                        ..SolvedExprHint::default()
                    });
            }
        }
        for (ekey, sp, args) in core::mem::take(&mut self.call_args) {
            let args = args.into_iter().map(|a| match a? {
                InferArg::Type(t) => self
                    .cx
                    .materialize_final(self.bc.sema, t, sp)
                    .map(MonoArg::Type),
                InferArg::Const(c) => match self.cx.resolve_const(c) {
                    InferConst::Concrete(v) => Some(MonoArg::Const(v)),
                    _ => None,
                },
            });
            let fn_args: Vec<_> = args.collect();
            let entry = out.entry(ekey).or_default();
            entry.span = sp;
            entry.fn_args = fn_args;
        }
        for (ekey, callee) in core::mem::take(&mut self.callees) {
            out.entry(ekey).or_default().callee = Some(callee);
        }
        let recorded_substs = core::mem::take(&mut self.call_substs);
        for (ekey, sp, subst) in recorded_substs {
            let mut gtypes = BTreeMap::new();
            let mut gconsts = BTreeMap::new();
            for (k, v) in subst.types {
                if let Some(ct) = self.cx.materialize_final(self.bc.sema, v, sp) {
                    gtypes.insert(k, ct);
                }
            }
            for (k, c) in subst.consts {
                if let InferConst::Concrete(val) = self.cx.resolve_const(c) {
                    gconsts.insert(k, (val, TY_USIZE));
                }
            }
            if !gtypes.is_empty() || !gconsts.is_empty() {
                let entry = out.entry(ekey).or_insert_with(|| SolvedExprHint {
                    span: sp,
                    ..SolvedExprHint::default()
                });
                if entry.span == Span::DUMMY {
                    entry.span = sp;
                }
                for (k, v) in gtypes {
                    entry.generic_types.entry(k).or_insert(v);
                }
                for (k, v) in gconsts {
                    entry.generic_consts.entry(k).or_insert(v);
                }
            }
        }
        out
    }

    pub(super) fn drain_ready_closures(&mut self) {
        if self.deferred_closures.is_empty() || self.budget == 0 {
            return;
        }
        self.cx.solve_obligations(self.bc.sema);
        for _ in 0..4 {
            if self.deferred_closures.is_empty() || self.budget == 0 {
                break;
            }
            let pending = core::mem::take(&mut self.deferred_closures);
            let mut still_waiting = Vec::new();
            let mut ran_any = false;
            for (param_tys, cparams, mut cenv, ret_ty, body, rec) in pending {
                let params_head_ready = param_tys.iter().all(|&pt| {
                    let mut cur = self.cx.resolve_shallow(pt);
                    while let InferTy::Ref { inner, .. } = *self.cx.node(cur) {
                        cur = self.cx.resolve_shallow(inner);
                    }
                    !matches!(self.cx.node(cur), InferTy::Var(_))
                });
                if self.budget > 0 && params_head_ready {
                    ran_any = true;
                    self.budget = self.budget.saturating_sub(1);
                    for (cp, &pt) in cparams.iter().zip(param_tys.iter()) {
                        self.bind_pat_into_env(&cp.pat, pt, &mut cenv);
                    }
                    let prev_rec = self.record_spans;
                    let prev_ret = self.current_fn_ret.replace(ret_ty);
                    self.record_spans = rec;
                    if let ExprKind::Block { block, .. } = &body.kind {
                        let mut ctracked = BTreeSet::new();
                        self.collect_stmt_constraints(
                            &block.stmts,
                            None,
                            None,
                            &mut cenv,
                            &mut ctracked,
                            0,
                        );
                        if let Some(t) = block.tail.as_deref() {
                            self.collect_expr_constraints(t, &mut cenv, &ctracked, 0);
                            let bty = self.lower_value_expr(t, &cenv);
                            self.unify_arg_with_param(bty, ret_ty);
                        } else if block.stmts.is_empty() {
                            let unit = self.cx.concrete(TY_UNIT);
                            self.unify_arg_with_param(unit, ret_ty);
                        }
                    } else {
                        let bty = self.lower_value_expr(body, &cenv);
                        self.unify_arg_with_param(bty, ret_ty);
                    }
                    self.current_fn_ret = prev_ret;
                    self.record_spans = prev_rec;
                } else {
                    still_waiting.push((param_tys, cparams, cenv, ret_ty, body, rec));
                }
            }
            let newly_added = core::mem::take(&mut self.deferred_closures);
            self.deferred_closures = still_waiting;
            self.deferred_closures.extend(newly_added);
            if !ran_any {
                break;
            }
            self.cx.solve_obligations(self.bc.sema);
        }
    }

    pub(super) fn solve_worklist(&mut self) {
        self.cx.solve_obligations(self.bc.sema);
        for _ in 0..8 {
            if self.deferred_closures.is_empty() || self.budget == 0 {
                if self.drain_try_err_constraints() {
                    self.cx.solve_obligations(self.bc.sema);
                    continue;
                }
                break;
            }
            let wave = core::mem::take(&mut self.deferred_closures);
            for (param_tys, cparams, mut cenv, ret_ty, body, rec) in wave {
                if self.budget == 0 {
                    break;
                }
                for (cp, &pt) in cparams.iter().zip(param_tys.iter()) {
                    self.bind_pat_into_env(&cp.pat, pt, &mut cenv);
                }
                let prev_rec = self.record_spans;
                let prev_ret = self.current_fn_ret.replace(ret_ty);
                self.record_spans = rec;
                if let ExprKind::Block { block, .. } = &body.kind {
                    let mut ctracked = BTreeSet::new();
                    self.collect_stmt_constraints(
                        &block.stmts,
                        None,
                        None,
                        &mut cenv,
                        &mut ctracked,
                        0,
                    );
                    if let Some(t) = block.tail.as_deref() {
                        self.collect_expr_constraints(t, &mut cenv, &ctracked, 0);
                        let bty = self.lower_value_expr(t, &cenv);
                        self.unify_arg_with_param(bty, ret_ty);
                    } else if block.stmts.is_empty() {
                        let unit = self.cx.concrete(TY_UNIT);
                        self.unify_arg_with_param(unit, ret_ty);
                    }
                } else {
                    let bty = self.lower_value_expr(body, &cenv);
                    self.unify_arg_with_param(bty, ret_ty);
                }
                self.current_fn_ret = prev_ret;
                self.record_spans = prev_rec;
            }
            self.cx.solve_obligations(self.bc.sema);
        }
    }

    fn lower_incomplete_init(&mut self, init: &'a Expr) -> Option<InferTyId> {
        if let Some(vb) = is_vec_macro_block(init)
            && let Some(vgid) = self.bc.sema.core_vec_gid()
        {
            let elem_var = self.cx.fresh_ty_var();
            for st in &vb.stmts {
                if let StmtKind::Expr {
                    expr:
                        Expr {
                            kind: ExprKind::MethodCall(__mc),
                            ..
                        },
                    ..
                } = &st.kind
                    && let MethodCallExpr { method, args, .. } = __mc.as_ref()
                    && method == "push"
                    && args.len() == 1
                {
                    let et = self.lower_value_expr(&args[0], &BTreeMap::new());
                    let _ = self.cx.unify(self.bc.sema, elem_var, et);
                } else if let StmtKind::Let(__ls) = &st.kind
                    && let LetStmt {
                        pat:
                            Pat {
                                kind: PatKind::Ident { name, .. },
                                ..
                            },
                        init: Some(vi),
                        ..
                    } = __ls.as_ref()
                    && name == "__vec_val"
                {
                    let et = self.lower_value_expr(vi, &BTreeMap::new());
                    let _ = self.cx.unify(self.bc.sema, elem_var, et);
                }
            }
            return Some(self.cx.alloc(InferTy::Adt {
                gid: vgid,
                args: vec![InferArg::Type(elem_var)],
            }));
        }
        if let ExprKind::Try(inner) = &init.kind {
            let inner_ty = self.lower_incomplete_init(inner)?;
            return self.unwrap_try_ok_infer_ty(inner_ty);
        }
        if let ExprKind::Block { block, .. } = &init.kind
            && let Some(t) = block.tail.as_deref()
        {
            return self.lower_incomplete_init(t);
        }
        if let ExprKind::If {
            then_blk,
            else_expr,
            ..
        } = &init.kind
        {
            let t1 = then_blk
                .tail
                .as_deref()
                .and_then(|t| self.lower_incomplete_init(t));
            let t2 = else_expr
                .as_deref()
                .and_then(|e| self.lower_incomplete_init(e));
            match (t1, t2) {
                (Some(a), Some(b)) => {
                    let _ = self.cx.unify(self.bc.sema, a, b);
                    return Some(a);
                }
                (Some(a), None) => return Some(a),
                (None, Some(b)) => return Some(b),
                (None, None) => {}
            }
        }
        if let ExprKind::IfLet(il) = &init.kind {
            let t1 = il
                .then_blk
                .tail
                .as_deref()
                .and_then(|t| self.lower_incomplete_init(t));
            let t2 = il
                .else_expr
                .as_deref()
                .and_then(|e| self.lower_incomplete_init(e));
            match (t1, t2) {
                (Some(a), Some(b)) => {
                    let _ = self.cx.unify(self.bc.sema, a, b);
                    return Some(a);
                }
                (Some(a), None) => return Some(a),
                (None, Some(b)) => return Some(b),
                (None, None) => {}
            }
        }
        if let ExprKind::MethodCall(mc) = &init.kind {
            let empty_env = BTreeMap::new();
            let recv_ty = self
                .lower_incomplete_init(&mc.receiver)
                .unwrap_or_else(|| self.lower_value_expr(&mc.receiver, &empty_env));
            if let Some(ret) = self.unify_method_call(
                recv_ty,
                &mc.method,
                &mc.ty_args,
                &mc.args,
                &empty_env,
                expr_key(init),
                init.span,
            ) && self.cx.has_unresolved_var(ret)
            {
                return Some(ret);
            }
            return None;
        }
        if let ExprKind::Path { segs, args: __pa } = &init.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some((raw_gid, _)) = self
                .bc
                .sema
                .resolve_generic_enum_variant_path(segs, self.bc.mod_id)
        {
            let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
            let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
            let args: Vec<InferArg> = tpl
                .generics
                .iter()
                .map(|gp| match gp {
                    GenericParam::Type(_) => InferArg::Type(self.cx.fresh_ty_var()),
                    GenericParam::Const(_) => InferArg::Const(self.cx.fresh_const_var()),
                })
                .collect();
            return Some(self.cx.alloc(InferTy::Adt { gid, args }));
        }
        if let ExprKind::Call { callee, args } = &init.kind
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
        {
            if __pa.ty_args().is_empty()
                && segs.len() >= 2
                && let Some(raw_gid) = self
                    .bc
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.bc.mod_id)
            {
                return self.lower_generic_assoc_ctor(
                    raw_gid,
                    __pa.parent_ty_args(),
                    segs.last().unwrap(),
                    args,
                    &BTreeMap::new(),
                    expr_key(init),
                    init.span,
                );
            }
            if __pa.parent_ty_args().is_empty()
                && let Some(ret) = self.lower_call_in_env(init, &BTreeMap::new())
                && self.cx.has_unresolved_var(ret)
            {
                return Some(ret);
            }
        }
        None
    }

    fn lower_incomplete_call_ret(&mut self, init: &'a Expr) -> Option<InferTyId> {
        if let ExprKind::Try(inner) = &init.kind {
            let inner_ty = self.lower_incomplete_call_ret(inner)?;
            return self.unwrap_try_ok_infer_ty(inner_ty);
        }
        if let ExprKind::MethodCall(mc) = &init.kind {
            let empty_env = BTreeMap::new();
            let rty = self.lower_value_expr(&mc.receiver, &empty_env);
            let ret = self.unify_method_call(
                rty,
                &mc.method,
                &mc.ty_args,
                &mc.args,
                &empty_env,
                expr_key(init),
                init.span,
            )?;
            if self.cx.has_unresolved_var(ret) {
                return Some(ret);
            }
            return None;
        }
        self.lower_call_in_env(init, &BTreeMap::new())
    }

    pub(super) fn lower_call_in_env(
        &mut self,
        init: &'a Expr,
        env: &BTreeMap<String, InferTyId>,
    ) -> Option<InferTyId> {
        let ExprKind::Call { callee, args } = &init.kind else {
            return None;
        };
        if let ExprKind::QualifiedPath(qp) = &callee.kind {
            return self.lower_qualified_path_call(qp, args, env, expr_key(init), init.span);
        }
        let ExprKind::Path { segs, args: __pa } = &callee.kind else {
            return None;
        };
        let parent_ty_args = __pa.parent_ty_args();
        let ty_args = __pa.ty_args();
        if !parent_ty_args.is_empty() {
            return None;
        }
        if let Some(gfid) = self.bc.sema.resolve_generic_fn_path(segs, self.bc.mod_id) {
            let tpl = self.bc.sema.generic_fns[gfid.0 as usize].clone();
            let param_tes: Vec<&TypeExpr> = tpl
                .decl
                .params
                .iter()
                .filter_map(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    FnParam::SelfParam { .. } => None,
                })
                .collect();
            if param_tes.len() == args.len() {
                let mut subst = InferSubst::default();
                self.instantiate_generics(
                    &tpl.decl.generics,
                    ty_args,
                    &tpl.decl.where_trait_bounds,
                    &mut subst,
                );
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &tpl.decl.generics,
                    &tpl.decl.where_trait_bounds,
                    &tpl.decl.where_assoc_bounds,
                    tpl.mod_id,
                    None,
                    &subst,
                );
                for (arg_e, pte) in args.iter().zip(param_tes.iter()) {
                    let p_ty = self
                        .cx
                        .lower_type_expr(self.bc.sema, pte, tpl.mod_id, None, &subst);
                    let a_ty = self.lower_value_expr(arg_e, env);
                    self.unify_arg_with_param(a_ty, p_ty);
                }
                let ret_ty = match tpl.decl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, tpl.mod_id, None, &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                self.record_subst(expr_key(init), init.span, subst);
                return Some(ret_ty);
            }
        }
        if segs.len() >= 2
            && ty_args.is_empty()
            && let Some(raw_gid) = self
                .bc
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.bc.mod_id)
        {
            return self.lower_generic_assoc_ctor(
                raw_gid,
                parent_ty_args,
                segs.last().unwrap(),
                args,
                env,
                expr_key(init),
                init.span,
            );
        }
        let trait_method_tid = if segs.len() >= 2 {
            self.bc
                .sema
                .resolve_trait_path(&segs[..segs.len() - 1], self.bc.mod_id)
        } else {
            None
        };
        if let Some(tid) = trait_method_tid {
            let mname = segs.last().unwrap();
            let found_item = self
                .bc
                .sema
                .collect_supertraits(tid)
                .into_iter()
                .find_map(|stid| {
                    let tr = &self.bc.sema.traits[stid.0 as usize];
                    tr.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == *mname => {
                            Some((stid, tr.mod_id, tr.decl.generics.clone(), f.clone()))
                        }
                        _ => None,
                    })
                });
            if let Some((decl_tid, tr_mod, tr_gens, fdecl)) = found_item
                && fdecl.params.len() == args.len()
            {
                let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                let (self_ty, skip_n) =
                    if let Some(FnParam::SelfParam { is_ref, .. }) = fdecl.params.first() {
                        let raw_self = self.lower_value_expr(&args[0], env);
                        let st = if *is_ref {
                            let r = self.cx.resolve_shallow(raw_self);
                            match self.cx.node(r).clone() {
                                InferTy::Ref { inner, .. } => self.cx.resolve_shallow(inner),
                                InferTy::Concrete(ct)
                                | InferTy::Opaque {
                                    underlying: Some(ct),
                                    ..
                                } => match *self.bc.sema.types.get(ct) {
                                    TypeKind::Ref { inner, .. } => self.cx.concrete(inner),
                                    _ => r,
                                },
                                _ => r,
                            }
                        } else {
                            raw_self
                        };
                        (st, 1usize)
                    } else {
                        (self.cx.fresh_ty_var(), 0usize)
                    };
                let mut subst = InferSubst {
                    self_trait_id: Some(decl_tid),
                    ..Default::default()
                };
                let mut trait_args = Vec::with_capacity(tr_gens.len());
                for (idx, gp) in tr_gens.iter().enumerate() {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = if decl_tid == tid
                                && let Some(GenericArg::Type(ate)) = parent_ty_args.get(idx)
                            {
                                self.cx.lower_type_expr(
                                    self.bc.sema,
                                    ate,
                                    self.bc.mod_id,
                                    cur_self,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_ty_var()
                            };
                            subst.types.insert(tp.name.clone(), v);
                            trait_args.push(InferArg::Type(v));
                        }
                        GenericParam::Const(cp) => {
                            let c = if decl_tid == tid
                                && let Some(GenericArg::Const(ace)) = parent_ty_args.get(idx)
                            {
                                self.cx.lower_const_expr(
                                    self.bc.sema,
                                    ace,
                                    self.bc.mod_id,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_const_var()
                            };
                            subst.consts.insert(cp.name.clone(), c);
                            trait_args.push(InferArg::Const(c));
                        }
                    }
                }
                subst.self_trait_args = trait_args.clone();
                self.instantiate_generics(
                    &fdecl.generics,
                    ty_args,
                    &fdecl.where_trait_bounds,
                    &mut subst,
                );
                self.cx.register(Obligation::Trait(TraitPredicate {
                    self_ty,
                    trait_id: decl_tid,
                    args: trait_args,
                    assoc_eqs: Vec::new(),
                }));
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &fdecl.generics,
                    &fdecl.where_trait_bounds,
                    &fdecl.where_assoc_bounds,
                    tr_mod,
                    Some(self_ty),
                    &subst,
                );
                for (arg_e, p) in args
                    .iter()
                    .skip(skip_n)
                    .zip(fdecl.params.iter().skip(skip_n))
                {
                    if let FnParam::Typed { ty: pte, .. } = p {
                        let pt = self.cx.lower_type_expr(
                            self.bc.sema,
                            pte,
                            tr_mod,
                            Some(self_ty),
                            &subst,
                        );
                        let at = self.lower_value_expr(arg_e, env);
                        self.unify_arg_with_param(at, pt);
                    }
                }
                let ret_ty = match fdecl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, tr_mod, Some(self_ty), &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                self.cx.solve_obligations(self.bc.sema);
                subst.types.insert(String::from("Self"), self_ty);
                self.record_subst(expr_key(init), init.span, subst);
                return Some(ret_ty);
            }
        }
        let is_trait_method_path = trait_method_tid.is_some();
        if !is_trait_method_path
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(fid) = self
                .bc
                .sema
                .resolve_fn_path(segs, self.bc.mod_id, self.bc.self_ty)
        {
            let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
            if sig.params.len() == args.len() {
                let ret = self.lower_fn_sig_ret(fid, &sig);
                return Some(self.check_sig_call(args, &sig.params, ret, env));
            }
        }
        if !is_trait_method_path
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(eid) = self.bc.sema.resolve_extern_fn_path(segs, self.bc.mod_id)
        {
            let sig = self.bc.sema.extern_fns[eid.0 as usize].clone();
            if (!sig.is_variadic && args.len() == sig.params.len())
                || (sig.is_variadic && args.len() >= sig.params.len())
            {
                let ret = self.cx.concrete(sig.ret);
                return Some(self.check_sig_call(args, &sig.params, ret, env));
            }
        }
        if !is_trait_method_path
            && parent_ty_args.is_empty()
            && let Some(fn_sig) =
                self.lower_fn_item_path(segs, ty_args, expr_key(init), callee.span)
            && let InferTy::FnSig { params, ret, .. } = self.cx.node(fn_sig).clone()
            && params.len() == args.len()
        {
            for (arg_e, pt) in args.iter().zip(params) {
                let a_ty = self.lower_value_expr(arg_e, env);
                self.unify_arg_with_param(a_ty, pt);
            }
            return Some(ret);
        }
        None
    }

    fn unwrap_try_ok_infer_ty(&mut self, ty: InferTyId) -> Option<InferTyId> {
        let res = self.cx.resolve_shallow(ty);
        match self.cx.node(res).clone() {
            InferTy::Adt { gid, args } => {
                let canon = self.bc.sema.unwrap_generic_type_alias(gid);
                if (Some(canon) == self.bc.sema.core_result_gid()
                    || Some(canon) == self.bc.sema.core_option_gid())
                    && let Some(InferArg::Type(ok_t)) = args.first().copied()
                {
                    return Some(ok_t);
                }
                None
            }
            InferTy::Concrete(ct) => {
                if let TypeKind::Enum(et) = self.bc.sema.types.get(ct).clone()
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                {
                    return Some(self.cx.concrete(v.fields[0].ty));
                }
                None
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_generic_assoc_ctor(
        &mut self,
        raw_gid: GenericTypeId,
        parent_ty_args: &[GenericArg],
        method: &str,
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        call_span: Span,
    ) -> Option<InferTyId> {
        let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
        let mut pre_lowered_args: Option<Vec<InferTyId>> = None;
        let (imp_mod, imp_block, fdecl, fn_mod) = if let Some((_, imp, fdecl, _)) = self
            .bc
            .sema
            .find_generic_impl_for_type_template(gid, method)
        {
            (imp.mod_id, imp.block, fdecl, imp.mod_id)
        } else {
            self.bc.sema.sync_trait_impl_index();
            let mut cands: Vec<(usize, alloc::rc::Rc<ImplBlock>, FnDecl, usize)> = Vec::new();
            if let Some(ti_idxs) = self
                .bc
                .sema
                .trait_impl_by_generic_target
                .get(&(gid, String::from(method)))
                .cloned()
            {
                for ti_idx in ti_idxs {
                    let ti = &self.bc.sema.trait_impls[ti_idx];
                    let Some((fd, _, fmod, _)) =
                        self.bc.sema.lookup_trait_impl_or_default_method(ti, method)
                    else {
                        continue;
                    };
                    if matches!(fd.params.first(), Some(FnParam::SelfParam { .. })) {
                        continue;
                    }
                    let tparams = fd
                        .params
                        .iter()
                        .filter(|p| matches!(p, FnParam::Typed { .. }))
                        .count();
                    if tparams != args.len() {
                        continue;
                    }
                    cands.push((ti.mod_id, alloc::rc::Rc::clone(&ti.block), fd, fmod));
                }
            }
            if cands.is_empty() {
                return None;
            }
            if cands.len() == 1 {
                cands.pop().unwrap()
            } else {
                let lowered: Vec<InferTyId> =
                    args.iter().map(|a| self.lower_value_expr(a, env)).collect();
                let mut matched_idx: Option<usize> = None;
                let mut ambig = false;
                for (ci, (cmod, cblock, cfd, cfmod)) in cands.iter().enumerate() {
                    let snap = self.cx.snapshot_light();
                    let mut csubst = InferSubst::default();
                    for gp in &cblock.generics {
                        match gp {
                            GenericParam::Type(tp) => {
                                let v = self
                                    .cx
                                    .fresh_ty_var_for_param(tp, &cblock.where_trait_bounds);
                                csubst.types.insert(tp.name.clone(), v);
                            }
                            GenericParam::Const(cp) => {
                                csubst
                                    .consts
                                    .insert(cp.name.clone(), self.cx.fresh_const_var());
                            }
                        }
                    }
                    for gp in &cfd.generics {
                        match gp {
                            GenericParam::Type(tp) => {
                                let v = self.cx.fresh_ty_var_for_param(tp, &cfd.where_trait_bounds);
                                csubst.types.insert(tp.name.clone(), v);
                            }
                            GenericParam::Const(cp) => {
                                csubst
                                    .consts
                                    .insert(cp.name.clone(), self.cx.fresh_const_var());
                            }
                        }
                    }
                    let cself =
                        self.cx
                            .lower_type_expr(self.bc.sema, &cblock.target, *cmod, None, &csubst);
                    let mut ok = true;
                    let mut ai = 0usize;
                    for p in &cfd.params {
                        let FnParam::Typed { ty: pte, .. } = p else {
                            continue;
                        };
                        let pt = self.cx.lower_type_expr(
                            self.bc.sema,
                            pte,
                            *cfmod,
                            Some(cself),
                            &csubst,
                        );
                        if self.cx.unify(self.bc.sema, lowered[ai], pt).is_err() {
                            ok = false;
                            break;
                        }
                        ai += 1;
                    }
                    self.cx.rollback_light(snap);
                    if ok {
                        if matched_idx.is_some() {
                            ambig = true;
                            break;
                        }
                        matched_idx = Some(ci);
                    }
                }
                if ambig {
                    return Some(self.cx.fresh_ty_var());
                }
                let idx = matched_idx?;
                pre_lowered_args = Some(lowered);
                cands.swap_remove(idx)
            }
        };
        let param_tes: Vec<&TypeExpr> = fdecl
            .params
            .iter()
            .filter_map(|p| match p {
                FnParam::Typed { ty, .. } => Some(ty),
                FnParam::SelfParam { .. } => None,
            })
            .collect();
        if param_tes.len() != args.len() {
            return None;
        }
        let mut subst = InferSubst::default();
        for gp in &imp_block.generics {
            match gp {
                GenericParam::Type(__tp) => {
                    let v = self
                        .cx
                        .fresh_ty_var_for_param(__tp, &imp_block.where_trait_bounds);
                    subst.types.insert(__tp.name.clone(), v);
                }
                GenericParam::Const(__cp) => {
                    subst
                        .consts
                        .insert(__cp.name.clone(), self.cx.fresh_const_var());
                }
            }
        }
        for gp in &fdecl.generics {
            match gp {
                GenericParam::Type(__tp) => {
                    let v = self
                        .cx
                        .fresh_ty_var_for_param(__tp, &fdecl.where_trait_bounds);
                    subst.types.insert(__tp.name.clone(), v);
                }
                GenericParam::Const(__cp) => {
                    subst
                        .consts
                        .insert(__cp.name.clone(), self.cx.fresh_const_var());
                }
            }
        }
        let self_infer =
            self.cx
                .lower_type_expr(self.bc.sema, &imp_block.target, imp_mod, None, &subst);
        if !parent_ty_args.is_empty() || raw_gid != gid {
            let tpl = self.bc.sema.generic_types[raw_gid.0 as usize].clone();
            let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
            let mut p_subst = InferSubst::default();
            let mut p_args = Vec::with_capacity(tpl.generics.len());
            for (idx, gp) in tpl.generics.iter().enumerate() {
                match gp {
                    GenericParam::Type(tp) => {
                        let v = if let Some(GenericArg::Type(ate)) = parent_ty_args.get(idx) {
                            self.cx.lower_type_expr(
                                self.bc.sema,
                                ate,
                                self.bc.mod_id,
                                cur_self,
                                &InferSubst::default(),
                            )
                        } else if !parent_ty_args.is_empty()
                            && let Some(def_te) = &tp.default
                        {
                            self.cx.lower_type_expr(
                                self.bc.sema,
                                def_te,
                                tpl.mod_id,
                                None,
                                &p_subst,
                            )
                        } else {
                            self.cx.fresh_ty_var()
                        };
                        p_subst.types.insert(tp.name.clone(), v);
                        p_args.push(InferArg::Type(v));
                    }
                    GenericParam::Const(cp) => {
                        let c = if let Some(GenericArg::Const(ace)) = parent_ty_args.get(idx) {
                            self.cx.lower_const_expr(
                                self.bc.sema,
                                ace,
                                self.bc.mod_id,
                                &InferSubst::default(),
                            )
                        } else if !parent_ty_args.is_empty()
                            && let Some(def_ce) = &cp.default
                        {
                            self.cx
                                .lower_const_expr(self.bc.sema, def_ce, tpl.mod_id, &p_subst)
                        } else {
                            self.cx.fresh_const_var()
                        };
                        p_subst.consts.insert(cp.name.clone(), c);
                        p_args.push(InferArg::Const(c));
                    }
                }
            }
            let explicit_self = if let GenericTypeKind::Alias(alias_te) = &tpl.kind {
                self.cx
                    .lower_type_expr(self.bc.sema, alias_te, tpl.mod_id, None, &p_subst)
            } else {
                self.cx.alloc(InferTy::Adt {
                    gid: raw_gid,
                    args: p_args,
                })
            };
            let _ = self.cx.unify(self.bc.sema, self_infer, explicit_self);
        }
        self.cx.enqueue_generic_bounds(
            self.bc.sema,
            &imp_block.generics,
            &imp_block.where_trait_bounds,
            &imp_block.where_assoc_bounds,
            imp_mod,
            Some(self_infer),
            &subst,
        );
        self.cx.enqueue_generic_bounds(
            self.bc.sema,
            &fdecl.generics,
            &fdecl.where_trait_bounds,
            &fdecl.where_assoc_bounds,
            fn_mod,
            Some(self_infer),
            &subst,
        );
        for (i, (arg_e, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
            let pt = self
                .cx
                .lower_type_expr(self.bc.sema, pte, fn_mod, Some(self_infer), &subst);
            let at = pre_lowered_args
                .as_ref()
                .map(|v| v[i])
                .unwrap_or_else(|| self.lower_value_expr(arg_e, env));
            self.unify_arg_with_param(at, pt);
        }
        let ret_ty = match fdecl.ret.as_ref() {
            Some(rte) => {
                self.cx
                    .lower_type_expr(self.bc.sema, rte, fn_mod, Some(self_infer), &subst)
            }
            None => self_infer,
        };
        self.record_subst(call_key, call_span, subst);
        Some(ret_ty)
    }

    pub(super) fn lower_local_var(&mut self, vname: &str, lty: TypeId) -> InferTyId {
        if let Some(hints) = self.bc.param_trait_bound_hints.get(vname).cloned()
            && !hints.is_empty()
        {
            let mut preds = Vec::new();
            let base = self.cx.concrete(lty);
            let mut fn_sig = None;
            if let Some(ci) = self.bc.sema.closures.get(&lty) {
                let ps = ci.params.iter().map(|&p| self.cx.concrete(p)).collect();
                let r = self.cx.concrete(ci.ret);
                fn_sig = Some((ps, r));
            } else if let TypeKind::FnPtr(fp) = self.bc.sema.types.get(lty).clone() {
                let ps = fp.params.iter().map(|&p| self.cx.concrete(p)).collect();
                let r = self.cx.concrete(fp.ret);
                fn_sig = Some((ps, r));
            }
            for (tid, targs) in hints {
                let iargs = targs
                    .into_iter()
                    .map(|t| InferArg::Type(self.cx.concrete(t)))
                    .collect();
                preds.push(TraitPredicate {
                    self_ty: base,
                    trait_id: tid,
                    args: iargs,
                    assoc_eqs: Vec::new(),
                });
            }
            return self.cx.alloc(InferTy::Opaque {
                bounds: preds,
                fn_sig,
                underlying: Some(lty),
            });
        }
        self.cx.concrete(lty)
    }

    pub(super) fn lower_value_expr(
        &mut self,
        expr: &'a Expr,
        env: &BTreeMap<String, InferTyId>,
    ) -> InferTyId {
        if self.whole_body {
            return self.check_expr(expr, env, None);
        }
        let ty = self.lower_value_expr_inner(expr, env);
        self.record_expr(expr_key(expr), expr.span, ty)
    }

    pub(super) fn lower_value_expr_inner(
        &mut self,
        expr: &'a Expr,
        env: &BTreeMap<String, InferTyId>,
    ) -> InferTyId {
        if self.budget == 0 {
            return self.cx.fresh_ty_var();
        }
        self.budget -= 1;
        match &expr.kind {
            ExprKind::IntLit { suffix: None, .. } => self.cx.fresh_int_var(),
            ExprKind::IntLit {
                suffix: Some(s), ..
            } => self.cx.concrete(self.bc.sema.int_suffix_to_type(*s)),
            ExprKind::FloatLit(__fl) if let FloatLitExpr { suffix: None, .. } = __fl.as_ref() => {
                self.cx.fresh_float_var()
            }
            ExprKind::FloatLit(__fl)
                if let FloatLitExpr {
                    suffix: Some(s), ..
                } = __fl.as_ref() =>
            {
                self.cx.concrete(match s {
                    FloatSuffix::F32 => TY_F32,
                    FloatSuffix::F64 => TY_F64,
                })
            }
            ExprKind::BoolLit(_) => self.cx.concrete(TY_BOOL),
            ExprKind::CharLit(_) => self.cx.concrete(TY_CHAR),
            ExprKind::ByteLit(_) => self.cx.concrete(TY_U8),
            ExprKind::StrLit(_) => self.cx.concrete(TY_STR_REF),
            ExprKind::ByteStrLit(bytes) => {
                let arr = self.bc.sema.types.intern_array(TY_U8, bytes.len() as u64);
                let r = self.bc.sema.types.intern_ref(false, arr);
                self.cx.concrete(r)
            }
            ExprKind::CStrLit(_) => match self.bc.sema.c_str_ref_ty(expr.span) {
                Ok(ty) => self.cx.concrete(ty),
                Err(_) => self.cx.fresh_ty_var(),
            },
            ExprKind::Path { segs, args: __pa } => {
                if segs.len() == 1 && __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty()
                {
                    if let Some(&t) = env.get(&segs[0]) {
                        return t;
                    }
                    if let Some((_, t)) = self.bc.lookup_local(&segs[0]) {
                        return self.lower_local_var(&segs[0], t);
                    }
                    if let Some(Some(t)) = self.bc.hint_env.get(&segs[0]) {
                        return self.cx.concrete(t);
                    }
                }
                if __pa.parent_ty_args().is_empty()
                    && let Some(fn_sig) =
                        self.lower_fn_item_path(segs, __pa.ty_args(), expr_key(expr), expr.span)
                {
                    return fn_sig;
                }
                if __pa.parent_ty_args().is_empty()
                    && let Some((raw_gid, vidx)) = self
                        .bc
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.bc.mod_id)
                {
                    let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
                    let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
                    if let GenericTypeKind::Enum(ed) = &tpl.kind
                        && let Some(v) = ed.variants.get(vidx)
                        && matches!(v.kind, StructKind::Unit)
                    {
                        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                        let mut adt_args = Vec::with_capacity(tpl.generics.len());
                        for (idx, gp) in tpl.generics.iter().enumerate() {
                            match gp {
                                GenericParam::Type(_) => {
                                    let tv = if let Some(GenericArg::Type(ate)) =
                                        __pa.ty_args().get(idx)
                                    {
                                        self.cx.lower_type_expr(
                                            self.bc.sema,
                                            ate,
                                            self.bc.mod_id,
                                            cur_self,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_ty_var()
                                    };
                                    adt_args.push(InferArg::Type(tv));
                                }
                                GenericParam::Const(_) => {
                                    let cv = if let Some(ga) = __pa.ty_args().get(idx) {
                                        self.cx.lower_generic_const_arg(
                                            self.bc.sema,
                                            ga,
                                            self.bc.mod_id,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_const_var()
                                    };
                                    adt_args.push(InferArg::Const(cv));
                                }
                            }
                        }
                        return self.cx.alloc(InferTy::Adt {
                            gid,
                            args: adt_args,
                        });
                    }
                }
                if segs.len() >= 2
                    && __pa.ty_args().is_empty()
                    && let Some(raw_gid) = self
                        .bc
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.bc.mod_id)
                {
                    let cname = segs.last().unwrap();
                    let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
                    let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
                    let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                    let parent_ty_args = __pa.parent_ty_args();
                    let mut adt_args = Vec::with_capacity(tpl.generics.len());
                    if raw_gid != gid {
                        let rtpl = self.bc.sema.generic_types[raw_gid.0 as usize].clone();
                        let mut rsubst = InferSubst::default();
                        for (idx, gp) in rtpl.generics.iter().enumerate() {
                            match gp {
                                GenericParam::Type(tp) => {
                                    let v = if let Some(GenericArg::Type(ate)) =
                                        parent_ty_args.get(idx)
                                    {
                                        self.cx.lower_type_expr(
                                            self.bc.sema,
                                            ate,
                                            self.bc.mod_id,
                                            cur_self,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_ty_var()
                                    };
                                    rsubst.types.insert(tp.name.clone(), v);
                                }
                                GenericParam::Const(cp) => {
                                    let c = if let Some(ga) = parent_ty_args.get(idx) {
                                        self.cx.lower_generic_const_arg(
                                            self.bc.sema,
                                            ga,
                                            self.bc.mod_id,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_const_var()
                                    };
                                    rsubst.consts.insert(cp.name.clone(), c);
                                }
                            }
                        }
                        if let GenericTypeKind::Alias(aliased_te) = &rtpl.kind {
                            let lowered = self.cx.lower_type_expr(
                                self.bc.sema,
                                aliased_te,
                                rtpl.mod_id,
                                None,
                                &rsubst,
                            );
                            if let InferTy::Adt { args, .. } = self.cx.node(lowered).clone() {
                                adt_args = args;
                            }
                        }
                    }
                    if adt_args.len() != tpl.generics.len() {
                        adt_args.clear();
                        for (idx, gp) in tpl.generics.iter().enumerate() {
                            match gp {
                                GenericParam::Type(_) => {
                                    let v = if let Some(GenericArg::Type(ate)) =
                                        parent_ty_args.get(idx)
                                    {
                                        self.cx.lower_type_expr(
                                            self.bc.sema,
                                            ate,
                                            self.bc.mod_id,
                                            cur_self,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_ty_var()
                                    };
                                    adt_args.push(InferArg::Type(v));
                                }
                                GenericParam::Const(_) => {
                                    let c = if let Some(ga) = parent_ty_args.get(idx) {
                                        self.cx.lower_generic_const_arg(
                                            self.bc.sema,
                                            ga,
                                            self.bc.mod_id,
                                            &InferSubst::default(),
                                        )
                                    } else {
                                        self.cx.fresh_const_var()
                                    };
                                    adt_args.push(InferArg::Const(c));
                                }
                            }
                        }
                    }
                    let adt_ty = self.cx.alloc(InferTy::Adt {
                        gid,
                        args: adt_args,
                    });
                    self.bc.sema.sync_generic_impl_index();
                    let g_idxs: Vec<usize> = self
                        .bc
                        .sema
                        .generic_impls_by_gid
                        .get(&gid)
                        .cloned()
                        .unwrap_or_default();
                    for idx in g_idxs {
                        let (imp_mod, block) = {
                            let imp = &self.bc.sema.generic_impls[idx];
                            (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
                        };
                        if let Some(const_te) = block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::Const(cd) if cd.name == *cname => Some(&cd.ty),
                            _ => None,
                        }) {
                            let mut isub = InferSubst::default();
                            for gp in &block.generics {
                                match gp {
                                    GenericParam::Type(tp) => {
                                        isub.types.insert(tp.name.clone(), self.cx.fresh_ty_var());
                                    }
                                    GenericParam::Const(cp) => {
                                        isub.consts
                                            .insert(cp.name.clone(), self.cx.fresh_const_var());
                                    }
                                }
                            }
                            let imp_self = self.cx.lower_type_expr(
                                self.bc.sema,
                                &block.target,
                                imp_mod,
                                None,
                                &isub,
                            );
                            let snap = self.cx.snapshot_light();
                            if self.cx.unify(self.bc.sema, imp_self, adt_ty).is_ok() {
                                return self.cx.lower_type_expr(
                                    self.bc.sema,
                                    const_te,
                                    imp_mod,
                                    Some(adt_ty),
                                    &isub,
                                );
                            }
                            self.cx.rollback_light(snap);
                            continue;
                        }
                        if let Some(fdecl) = block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::Fn(fd) if fd.name == *cname => Some(fd),
                            _ => None,
                        }) {
                            let mut isub = InferSubst::default();
                            for gp in &block.generics {
                                match gp {
                                    GenericParam::Type(tp) => {
                                        isub.types.insert(tp.name.clone(), self.cx.fresh_ty_var());
                                    }
                                    GenericParam::Const(cp) => {
                                        isub.consts
                                            .insert(cp.name.clone(), self.cx.fresh_const_var());
                                    }
                                }
                            }
                            for gp in &fdecl.generics {
                                match gp {
                                    GenericParam::Type(tp) => {
                                        isub.types.insert(tp.name.clone(), self.cx.fresh_ty_var());
                                    }
                                    GenericParam::Const(cp) => {
                                        isub.consts
                                            .insert(cp.name.clone(), self.cx.fresh_const_var());
                                    }
                                }
                            }
                            let imp_self = self.cx.lower_type_expr(
                                self.bc.sema,
                                &block.target,
                                imp_mod,
                                None,
                                &isub,
                            );
                            let snap = self.cx.snapshot_light();
                            if self.cx.unify(self.bc.sema, imp_self, adt_ty).is_ok() {
                                let mut p_tys = Vec::with_capacity(fdecl.params.len());
                                for p in &fdecl.params {
                                    match p {
                                        FnParam::SelfParam { is_ref, is_mut, .. } => {
                                            if *is_ref {
                                                p_tys.push(self.cx.alloc(InferTy::Ref {
                                                    mutable: *is_mut,
                                                    inner: adt_ty,
                                                }));
                                            } else {
                                                p_tys.push(adt_ty);
                                            }
                                        }
                                        FnParam::Typed { ty, .. } => {
                                            p_tys.push(self.cx.lower_type_expr(
                                                self.bc.sema,
                                                ty,
                                                imp_mod,
                                                Some(adt_ty),
                                                &isub,
                                            ));
                                        }
                                    }
                                }
                                let ret_ty = match &fdecl.ret {
                                    Some(rte) => self.cx.lower_type_expr(
                                        self.bc.sema,
                                        rte,
                                        imp_mod,
                                        Some(adt_ty),
                                        &isub,
                                    ),
                                    None => self.cx.concrete(TY_UNIT),
                                };
                                return self.cx.alloc(InferTy::FnSig {
                                    params: p_tys,
                                    ret: ret_ty,
                                    ptr: None,
                                });
                            }
                            self.cx.rollback_light(snap);
                        }
                    }
                }
                if let Some(t) = self.bc.quick_infer_expr_ty(expr) {
                    return self.cx.concrete(t);
                }
                self.cx.fresh_ty_var()
            }
            ExprKind::Field { base, field } => {
                if matches!(field, FieldName::Named(f) if f == "await") {
                    let bty = self.lower_value_expr(base, env);
                    return self.project_await_output(bty);
                }
                if !expr_mentions_env(expr, env)
                    && let Some(t) = self.bc.quick_infer_expr_ty(expr)
                {
                    return self.cx.concrete(t);
                }
                let bty = self.lower_value_expr(base, env);
                let mut cur = self.cx.resolve_shallow(bty);
                for _ in 0..4 {
                    match self.cx.node(cur).clone() {
                        InferTy::Ref { inner, .. } | InferTy::Ptr { inner, .. } => {
                            cur = self.cx.resolve_shallow(inner);
                        }
                        InferTy::Concrete(ct) => {
                            let base_ct = self.bc.sema.types.deref_inner(ct).unwrap_or(ct);
                            match self.bc.sema.types.get(base_ct).clone() {
                                TypeKind::Struct(st) => match field {
                                    FieldName::Named(fname) => {
                                        if let Some(f) = st.fields.iter().find(|f| f.name == *fname)
                                        {
                                            return self.cx.concrete(f.ty);
                                        }
                                    }
                                    FieldName::Index(idx) => {
                                        if let Some(f) = st.fields.get(*idx as usize) {
                                            return self.cx.concrete(f.ty);
                                        }
                                    }
                                },
                                TypeKind::Tuple(tt) => {
                                    if let FieldName::Index(idx) = field
                                        && let Some(&et) = tt.elems.get(*idx as usize)
                                    {
                                        return self.cx.concrete(et);
                                    }
                                }
                                _ => {}
                            }
                            if let Some(next) = self.step_concrete_deref(base_ct) {
                                cur = next;
                                continue;
                            }
                            break;
                        }
                        InferTy::Adt { gid, args } => {
                            let canon = self.bc.sema.unwrap_generic_type_alias(gid);
                            let tpl = self.bc.sema.generic_types[canon.0 as usize].clone();
                            let mut subst = InferSubst::default();
                            for (gp, ga) in tpl.generics.iter().zip(args.iter()) {
                                match (gp, ga) {
                                    (GenericParam::Type(tp), InferArg::Type(t)) => {
                                        subst.types.insert(tp.name.clone(), *t);
                                    }
                                    (GenericParam::Const(cp), InferArg::Const(c)) => {
                                        subst.consts.insert(cp.name.clone(), *c);
                                    }
                                    _ => {}
                                }
                            }
                            if let GenericTypeKind::Struct(sd) = &tpl.kind {
                                let field_te = match (&sd.kind, field) {
                                    (StructKind::Named(dfs), FieldName::Named(fname)) => {
                                        dfs.iter().find(|f| f.name == *fname).map(|f| &f.ty)
                                    }
                                    (StructKind::Tuple(tfs), FieldName::Index(idx)) => {
                                        tfs.get(*idx as usize).map(|f| &f.ty)
                                    }
                                    _ => None,
                                };
                                if let Some(fte) = field_te {
                                    return self.cx.lower_type_expr(
                                        self.bc.sema,
                                        fte,
                                        tpl.mod_id,
                                        Some(cur),
                                        &subst,
                                    );
                                }
                            }
                            if Some(canon) == self.bc.sema.core_box_gid()
                                && let Some(InferArg::Type(el)) = args.first().copied()
                            {
                                cur = self.cx.resolve_shallow(el);
                                continue;
                            }
                            if let Some(deref_tid) = self.bc.sema.core_trait_id("ops", "Deref") {
                                let snap = self.cx.snapshot();
                                let tv = self.cx.fresh_ty_var();
                                self.cx.register(Obligation::Projection {
                                    target: tv,
                                    self_ty: cur,
                                    trait_id: Some(deref_tid),
                                    trait_args: Vec::new(),
                                    assoc: String::from("Target"),
                                });
                                self.cx.solve_obligations(self.bc.sema);
                                let next = self.cx.resolve_shallow(tv);
                                if next != tv && next != cur {
                                    cur = next;
                                    continue;
                                }
                                self.cx.rollback(snap);
                            }
                            break;
                        }
                        InferTy::Tuple(es) => {
                            if let FieldName::Index(idx) = field
                                && let Some(&et) = es.get(*idx as usize)
                            {
                                return et;
                            }
                            break;
                        }
                        _ => break,
                    }
                }
                self.cx.fresh_ty_var()
            }
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr: inner,
            } => {
                let it = self.lower_value_expr(inner, env);
                self.cx.alloc(InferTy::Ref {
                    mutable: matches!(op, UnaryOp::AddrOfMut),
                    inner: it,
                })
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let it = self.lower_value_expr(inner, env);
                let res = self.cx.resolve_shallow(it);
                match self.cx.node(res).clone() {
                    InferTy::Ref { inner: ri, .. } | InferTy::Ptr { inner: ri, .. } => ri,
                    InferTy::Concrete(ct) => self
                        .step_concrete_deref(ct)
                        .unwrap_or_else(|| self.cx.fresh_ty_var()),
                    InferTy::Adt { gid, args } => {
                        let canon = self.bc.sema.unwrap_generic_type_alias(gid);
                        if Some(canon) == self.bc.sema.core_box_gid()
                            && let Some(InferArg::Type(el)) = args.first().copied()
                        {
                            self.cx.resolve_shallow(el)
                        } else if Some(canon) == self.bc.sema.core_vec_gid()
                            && let Some(InferArg::Type(el)) = args.first().copied()
                        {
                            self.cx.alloc(InferTy::Slice(el))
                        } else if let Some(dtid) = self.bc.sema.core_trait_id("ops", "Deref") {
                            let out_v = self.cx.fresh_ty_var();
                            self.cx.register(Obligation::Projection {
                                target: out_v,
                                self_ty: res,
                                trait_id: Some(dtid),
                                trait_args: Vec::new(),
                                assoc: String::from("Target"),
                            });
                            self.cx.solve_obligations(self.bc.sema);
                            self.cx.resolve_shallow(out_v)
                        } else {
                            self.cx.fresh_ty_var()
                        }
                    }
                    _ => self.cx.fresh_ty_var(),
                }
            }
            ExprKind::Try(inner) => {
                let it = self.lower_value_expr(inner, env);
                let ret_for_try = self.try_target().or_else(|| {
                    (!self.bc.is_inferring_ret).then(|| self.cx.concrete(self.bc.ret_ty))
                });
                if let Some(fret) = ret_for_try {
                    self.try_err_constraints.push((it, fret));
                }
                if let Some(ok_t) = self.unwrap_try_ok_infer_ty(it) {
                    ok_t
                } else {
                    let out_v = self.cx.fresh_ty_var();
                    if let Some(try_tid) = self.bc.sema.core_trait_id("ops", "Try") {
                        self.cx.register(Obligation::Projection {
                            target: out_v,
                            self_ty: it,
                            trait_id: Some(try_tid),
                            trait_args: Vec::new(),
                            assoc: String::from("Output"),
                        });
                    }
                    out_v
                }
            }
            ExprKind::Block { block, .. } => self.lower_block_value(block, env),
            ExprKind::Async(ae) => {
                let out_ty = if let Some(rte) = ae.ret.as_deref() {
                    let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                    self.cx.lower_type_expr(
                        self.bc.sema,
                        rte,
                        self.bc.mod_id,
                        cur_self,
                        &InferSubst::default(),
                    )
                } else {
                    let out_v = self.cx.fresh_ty_var();
                    let prev_ret = self.current_fn_ret.replace(out_v);
                    let bty = self.lower_block_value(&ae.body, env);
                    self.current_fn_ret = prev_ret;
                    let _ = self.cx.unify(self.bc.sema, bty, out_v);
                    out_v
                };
                if let Some(ftid) = self.bc.sema.core_trait_id("future", "Future") {
                    let dummy_self = self.cx.fresh_ty_var();
                    self.cx.alloc(InferTy::Opaque {
                        bounds: vec![TraitPredicate {
                            self_ty: dummy_self,
                            trait_id: ftid,
                            args: Vec::new(),
                            assoc_eqs: vec![(String::from("Output"), out_ty)],
                        }],
                        fn_sig: None,
                        underlying: None,
                    })
                } else {
                    self.cx.fresh_ty_var()
                }
            }
            ExprKind::Closure {
                params, ret, body, ..
            } => {
                let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                let mut param_tys = Vec::with_capacity(params.len());
                let cenv = env.clone();
                for cp in params {
                    let pt = cp
                        .ty
                        .as_ref()
                        .map(|te| {
                            self.cx.lower_type_expr(
                                self.bc.sema,
                                te,
                                self.bc.mod_id,
                                cur_self,
                                &InferSubst::default(),
                            )
                        })
                        .or_else(|| {
                            matches!(cp.pat.kind, PatKind::Ref { .. })
                                .then(|| self.infer_closure_param_pat_ty(&cp.pat))
                                .flatten()
                        })
                        .unwrap_or_else(|| self.cx.fresh_ty_var());
                    param_tys.push(pt);
                }
                let ret_ty = ret
                    .as_ref()
                    .map(|te| {
                        self.cx.lower_type_expr(
                            self.bc.sema,
                            te,
                            self.bc.mod_id,
                            cur_self,
                            &InferSubst::default(),
                        )
                    })
                    .unwrap_or_else(|| self.cx.fresh_ty_var());
                if self.visited_closures.insert(expr_key(expr)) {
                    self.deferred_closures.push((
                        param_tys.clone(),
                        params.as_slice(),
                        cenv,
                        ret_ty,
                        body.as_ref(),
                        self.record_spans,
                    ));
                }
                self.cx.alloc(InferTy::FnSig {
                    params: param_tys,
                    ret: ret_ty,
                    ptr: None,
                })
            }
            ExprKind::Array(es) => {
                let mut elem_ty = self.cx.fresh_ty_var();
                let mut elem_tys = Vec::with_capacity(es.len());
                for e in es {
                    elem_tys.push(self.lower_value_expr(e, env));
                }
                for et in elem_tys {
                    let et_res = self.cx.resolve_shallow(et);
                    if matches!(self.cx.node(et_res), InferTy::Concrete(t) if *t == TY_NEVER) {
                        continue;
                    }
                    let snap = self.cx.snapshot_light();
                    if self.cx.unify(self.bc.sema, elem_ty, et).is_ok() {
                        continue;
                    }
                    self.cx.rollback_light(snap);
                    if let Some(lub) = self.coerce_infer_lub(elem_ty, et) {
                        elem_ty = lub;
                    }
                }
                self.cx.alloc(InferTy::Array {
                    elem: elem_ty,
                    len: InferConst::Concrete(es.len() as i128),
                })
            }
            ExprKind::Tuple(es) => {
                if es.is_empty() {
                    self.cx.concrete(TY_UNIT)
                } else {
                    let ts = es.iter().map(|e| self.lower_value_expr(e, env)).collect();
                    self.cx.alloc(InferTy::Tuple(ts))
                }
            }
            ExprKind::Call { callee, args } => {
                if let Some(t) = self.lower_call_in_env(expr, env) {
                    self.drain_ready_closures();
                    return t;
                }
                let is_indirect = matches!(
                    callee.kind,
                    ExprKind::Call { .. }
                        | ExprKind::MethodCall(_)
                        | ExprKind::Closure { .. }
                        | ExprKind::Try(_)
                );
                if is_indirect || matches!(callee.kind, ExprKind::Path { .. }) {
                    let callee_ty = self.lower_value_expr(callee, env);
                    let callee_res = self.cx.resolve_shallow(callee_ty);
                    let callee_is_fn = is_indirect
                        || matches!(
                            self.cx.node(callee_res),
                            InferTy::FnSig { .. }
                                | InferTy::Opaque {
                                    fn_sig: Some(_),
                                    ..
                                }
                        )
                        || matches!(
                            self.cx.node(callee_res),
                            InferTy::Concrete(ct)
                                if self.bc.sema.closures.contains_key(ct)
                                    || matches!(self.bc.sema.types.get(*ct), TypeKind::FnPtr(_))
                                    || matches!(
                                        self.bc.sema.types.get(*ct),
                                        TypeKind::DynTrait(dt) if dt.fn_sig.is_some()
                                    )
                        );
                    if callee_is_fn {
                        let arg_tys: Vec<InferTyId> =
                            args.iter().map(|a| self.lower_value_expr(a, env)).collect();
                        let fn_sig_opt = match self.cx.node(callee_res).clone() {
                            InferTy::FnSig { params, ret, .. } => Some((params, ret)),
                            InferTy::Opaque {
                                fn_sig: Some((params, ret)),
                                ..
                            } => Some((params, ret)),
                            _ => None,
                        };
                        if let Some((param_tys, ret_ty)) = fn_sig_opt {
                            if param_tys.len() == arg_tys.len() {
                                for (at, pt) in arg_tys.into_iter().zip(param_tys) {
                                    self.unify_arg_with_param(at, pt);
                                }
                                self.drain_ready_closures();
                                return ret_ty;
                            }
                            self.had_conflict = true;
                        } else {
                            let ret_v = self.cx.fresh_ty_var();
                            let sig_id = self.cx.alloc(InferTy::FnSig {
                                params: arg_tys,
                                ret: ret_v,
                                ptr: None,
                            });
                            if self.cx.unify(self.bc.sema, callee_ty, sig_id).is_ok() {
                                self.drain_ready_closures();
                                return ret_v;
                            }
                        }
                    }
                }
                if !expr_mentions_env(expr, env)
                    && let Some(t) = self.bc.quick_infer_expr_ty(expr)
                {
                    return self.cx.concrete(t);
                }
                self.cx.fresh_ty_var()
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let mut then_env = env.clone();
                let mut empty_tracked = BTreeSet::new();
                self.collect_expr_constraints(cond, &mut then_env, &empty_tracked, 0);
                let t1 = if then_blk.tail.is_some() {
                    Some(self.lower_block_value(then_blk, &then_env))
                } else {
                    if !then_blk.stmts.is_empty() {
                        self.collect_stmt_constraints(
                            &then_blk.stmts,
                            None,
                            None,
                            &mut then_env,
                            &mut empty_tracked,
                            0,
                        );
                    }
                    None
                };
                let t2 = else_expr.as_deref().map(|e| self.lower_value_expr(e, env));
                match (t1, t2) {
                    (Some(a), Some(b)) => {
                        let _ = self.cx.unify(self.bc.sema, a, b);
                        a
                    }
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => self.cx.concrete(TY_UNIT),
                }
            }
            ExprKind::IfLet(il) => {
                let sty = self.lower_value_expr(&il.scrutinee, env);
                let mut then_env = env.clone();
                self.bind_pat_into_env(&il.pat, sty, &mut then_env);
                let t1 = if il.then_blk.tail.is_some() {
                    Some(self.lower_block_value(&il.then_blk, &then_env))
                } else {
                    if !il.then_blk.stmts.is_empty() {
                        let mut empty_tracked = BTreeSet::new();
                        self.collect_stmt_constraints(
                            &il.then_blk.stmts,
                            None,
                            None,
                            &mut then_env,
                            &mut empty_tracked,
                            0,
                        );
                    }
                    None
                };
                let t2 = il
                    .else_expr
                    .as_deref()
                    .map(|e| self.lower_value_expr(e, env));
                match (t1, t2) {
                    (Some(a), Some(b)) => {
                        let _ = self.cx.unify(self.bc.sema, a, b);
                        a
                    }
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => self.cx.concrete(TY_UNIT),
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                let sty = self.lower_value_expr(scrutinee, env);
                let out = self.cx.fresh_ty_var();
                for arm in arms {
                    let mut aenv = env.clone();
                    self.bind_pat_into_env(&arm.pat, sty, &mut aenv);
                    let bt = self.lower_value_expr(&arm.body, &aenv);
                    let _ = self.cx.unify(self.bc.sema, out, bt);
                }
                out
            }
            ExprKind::For(_) | ExprKind::While(_) | ExprKind::WhileLet(_) => {
                let mut loop_env = env.clone();
                let empty_tracked = BTreeSet::new();
                self.collect_expr_constraints(expr, &mut loop_env, &empty_tracked, 0);
                self.cx.concrete(TY_UNIT)
            }
            ExprKind::Loop { .. } => {
                let mut loop_env = env.clone();
                let empty_tracked = BTreeSet::new();
                self.collect_expr_constraints(expr, &mut loop_env, &empty_tracked, 0);
                self.cx.fresh_ty_var()
            }
            ExprKind::Cast { ty, .. } => {
                let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                self.cx.lower_type_expr(
                    self.bc.sema,
                    ty,
                    self.bc.mod_id,
                    cur_self,
                    &InferSubst::default(),
                )
            }
            ExprKind::StructLit(se) => {
                if let Some(raw_gid) = self
                    .bc
                    .sema
                    .resolve_generic_type_path(&se.path, self.bc.mod_id)
                {
                    let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
                    let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
                    let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                    let mut subst = InferSubst::default();
                    let mut adt_args = Vec::with_capacity(tpl.generics.len());
                    for (idx, gp) in tpl.generics.iter().enumerate() {
                        match gp {
                            GenericParam::Type(tp) => {
                                let v = if let Some(GenericArg::Type(ate)) = se.ty_args.get(idx) {
                                    self.cx.lower_type_expr(
                                        self.bc.sema,
                                        ate,
                                        self.bc.mod_id,
                                        cur_self,
                                        &InferSubst::default(),
                                    )
                                } else {
                                    self.cx.fresh_ty_var()
                                };
                                subst.types.insert(tp.name.clone(), v);
                                adt_args.push(InferArg::Type(v));
                            }
                            GenericParam::Const(cp) => {
                                let c = if let Some(GenericArg::Const(ace)) = se.ty_args.get(idx) {
                                    self.cx.lower_const_expr(
                                        self.bc.sema,
                                        ace,
                                        self.bc.mod_id,
                                        &InferSubst::default(),
                                    )
                                } else {
                                    self.cx.fresh_const_var()
                                };
                                subst.consts.insert(cp.name.clone(), c);
                                adt_args.push(InferArg::Const(c));
                            }
                        }
                    }
                    let adt_ty = self.cx.alloc(InferTy::Adt {
                        gid,
                        args: adt_args,
                    });
                    if let GenericTypeKind::Struct(sd) = &tpl.kind
                        && let StructKind::Named(dfs) = &sd.kind
                    {
                        for (fname, fexpr) in &se.fields {
                            let fv = self.lower_value_expr(fexpr, env);
                            if let Some(df) = dfs.iter().find(|f| &f.name == fname) {
                                let ft = self.cx.lower_type_expr(
                                    self.bc.sema,
                                    &df.ty,
                                    tpl.mod_id,
                                    Some(adt_ty),
                                    &subst,
                                );
                                self.unify_arg_with_param(fv, ft);
                            }
                        }
                    }
                    return adt_ty;
                }
                if let Some(sty) =
                    self.bc
                        .sema
                        .resolve_type_path(&se.path, self.bc.mod_id, self.bc.self_ty)
                    && let TypeKind::Struct(st) = self.bc.sema.types.get(sty).clone()
                {
                    for (fname, fexpr) in &se.fields {
                        let fv = self.lower_value_expr(fexpr, env);
                        if let Some(df) = st.fields.iter().find(|f| &f.name == fname) {
                            let ft = self.cx.concrete(df.ty);
                            self.unify_arg_with_param(fv, ft);
                        }
                    }
                    return self.cx.concrete(sty);
                }
                if let Some((ety, vidx)) = self.bc.sema.resolve_enum_variant_path(
                    &se.path,
                    self.bc.mod_id,
                    self.bc.self_ty,
                ) && let TypeKind::Enum(et) = self.bc.sema.types.get(ety).clone()
                    && let Some(v) = et.variants.get(vidx)
                {
                    for (fname, fexpr) in &se.fields {
                        let fv = self.lower_value_expr(fexpr, env);
                        if let Some(df) = v.fields.iter().find(|f| &f.name == fname) {
                            let ft = self.cx.concrete(df.ty);
                            self.unify_arg_with_param(fv, ft);
                        }
                    }
                    return self.cx.concrete(ety);
                }
                if !expr_mentions_env(expr, env)
                    && let Some(t) = self.bc.quick_infer_expr_ty(expr)
                {
                    return self.cx.concrete(t);
                }
                self.cx.fresh_ty_var()
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref();
                let rty = self.lower_value_expr(receiver, env);
                if let Some(ret) = self.unify_method_call(
                    rty,
                    method,
                    ty_args,
                    args,
                    env,
                    expr_key(expr),
                    expr.span,
                ) {
                    self.cx.solve_obligations(self.bc.sema);
                    self.drain_ready_closures();
                    return ret;
                }
                if !expr_mentions_env(expr, env)
                    && let Some(t) = self.bc.quick_infer_expr_ty(expr)
                {
                    return self.cx.concrete(t);
                }
                self.cx.fresh_ty_var()
            }
            ExprKind::Index { base, index } => {
                let raw_bty = self.lower_value_expr(base, env);
                let idx_is_range = matches!(index.kind, ExprKind::Range { .. });
                let idx_ty = self.lower_value_expr(index, env);
                let idx_is_range = idx_is_range
                    || matches!(
                        self.cx.node(self.cx.resolve_shallow(idx_ty)),
                        InferTy::Concrete(ct)
                            if self.bc.sema.mono_type_origin.get(ct).is_some_and(|(gid, _)| {
                                matches!(
                                    self.bc.sema.generic_types[gid.0 as usize].name.as_str(),
                                    "Range"
                                        | "RangeFrom"
                                        | "RangeTo"
                                        | "RangeInclusive"
                                        | "RangeToInclusive"
                                )
                            }) || matches!(
                                self.bc.sema.types.get(*ct),
                                TypeKind::Struct(st) if st.name == "RangeFull"
                            )
                    );
                let mut cur = self.cx.resolve_shallow(raw_bty);
                let mut deref_cur = cur;
                for _ in 0..4 {
                    match self.cx.node(deref_cur).clone() {
                        InferTy::Slice(el) | InferTy::Array { elem: el, .. } => {
                            if idx_is_range {
                                return self.cx.alloc(InferTy::Slice(el));
                            }
                            let usize_id = self.cx.concrete(TY_USIZE);
                            let _ = self.cx.unify(self.bc.sema, idx_ty, usize_id);
                            return el;
                        }
                        InferTy::Adt { gid, args }
                            if Some(self.bc.sema.unwrap_generic_type_alias(gid))
                                == self.bc.sema.core_vec_gid()
                                && let Some(InferArg::Type(el)) = args.first().copied() =>
                        {
                            if idx_is_range {
                                return self.cx.alloc(InferTy::Slice(el));
                            }
                            let usize_id = self.cx.concrete(TY_USIZE);
                            let _ = self.cx.unify(self.bc.sema, idx_ty, usize_id);
                            return el;
                        }
                        InferTy::Concrete(ct) => {
                            if idx_is_range
                                && (matches!(self.bc.sema.types.get(ct), TypeKind::Str)
                                    || self.bc.sema.is_string_ty(ct))
                            {
                                return self.cx.concrete(TY_STR);
                            }
                            if let Some(el) = self.bc.sema.vec_elem_ty(ct).or_else(|| {
                                match *self.bc.sema.types.get(ct) {
                                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(e),
                                    _ => None,
                                }
                            }) {
                                if idx_is_range {
                                    let sl = self.bc.sema.types.intern_slice(el);
                                    return self.cx.concrete(sl);
                                }
                                let usize_id = self.cx.concrete(TY_USIZE);
                                let _ = self.cx.unify(self.bc.sema, idx_ty, usize_id);
                                return self.cx.concrete(el);
                            }
                            if let Some(next) = self.step_concrete_deref(ct) {
                                deref_cur = next;
                                continue;
                            }
                            break;
                        }
                        InferTy::Ref { inner, .. } | InferTy::Ptr { inner, .. } => {
                            deref_cur = self.cx.resolve_shallow(inner);
                            cur = deref_cur;
                        }
                        _ => break,
                    }
                }
                if !idx_is_range && let Some(idx_tid) = self.bc.sema.core_trait_id("ops", "Index") {
                    let out_v = self.cx.fresh_ty_var();
                    self.cx.register(Obligation::Projection {
                        target: out_v,
                        self_ty: cur,
                        trait_id: Some(idx_tid),
                        trait_args: vec![InferArg::Type(idx_ty)],
                        assoc: String::from("Output"),
                    });
                    self.cx.solve_obligations(self.bc.sema);
                    return self.cx.resolve_shallow(out_v);
                }
                self.cx.fresh_ty_var()
            }
            ExprKind::Binary { lhs, rhs, op } => {
                let lt = self.lower_value_expr(lhs, env);
                let rt = self.lower_value_expr(rhs, env);
                let peel_num_ref =
                    |cx: &mut InferCx, sema: &crate::rust::sema::Sema, id: InferTyId| {
                        let r = cx.resolve_shallow(id);
                        match cx.node(r).clone() {
                            InferTy::Ref { inner, .. } => cx.resolve_shallow(inner),
                            InferTy::Concrete(ct) => match *sema.types.get(ct) {
                                TypeKind::Ref { inner, .. } if sema.types.is_numeric(inner) => {
                                    cx.concrete(inner)
                                }
                                _ => r,
                            },
                            _ => r,
                        }
                    };
                match op {
                    BinOpKind::Add
                    | BinOpKind::Sub
                    | BinOpKind::Mul
                    | BinOpKind::Div
                    | BinOpKind::Rem
                    | BinOpKind::BitAnd
                    | BinOpKind::BitOr
                    | BinOpKind::BitXor => {
                        let l_val = peel_num_ref(&mut self.cx, self.bc.sema, lt);
                        let r_val = peel_num_ref(&mut self.cx, self.bc.sema, rt);
                        let is_num_or_var =
                            |cx: &InferCx, sema: &crate::rust::sema::Sema, id: InferTyId| {
                                let r = cx.resolve_shallow(id);
                                match cx.node(r) {
                                    InferTy::Var(vid) => matches!(
                                        cx.var_kind(*vid),
                                        super::VarKind::Int | super::VarKind::Float
                                    ),
                                    InferTy::Concrete(ct)
                                    | InferTy::Opaque {
                                        underlying: Some(ct),
                                        ..
                                    } => sema.types.is_numeric(*ct) || *ct == TY_BOOL,
                                    _ => false,
                                }
                            };
                        if is_num_or_var(&self.cx, self.bc.sema, l_val)
                            && is_num_or_var(&self.cx, self.bc.sema, r_val)
                        {
                            let snap = self.cx.snapshot();
                            if self.cx.unify(self.bc.sema, l_val, r_val).is_ok() {
                                return l_val;
                            }
                            self.cx.rollback(snap);
                        }
                        let op_trait = match op {
                            BinOpKind::Add => "Add",
                            BinOpKind::Sub => "Sub",
                            BinOpKind::Mul => "Mul",
                            BinOpKind::Div => "Div",
                            BinOpKind::Rem => "Rem",
                            BinOpKind::BitAnd => "BitAnd",
                            BinOpKind::BitOr => "BitOr",
                            BinOpKind::BitXor => "BitXor",
                            _ => unreachable!(),
                        };
                        if let Some(otid) = self.bc.sema.core_trait_id("ops", op_trait) {
                            let out_v = self.cx.fresh_ty_var();
                            self.cx.register(Obligation::Projection {
                                target: out_v,
                                self_ty: l_val,
                                trait_id: Some(otid),
                                trait_args: vec![InferArg::Type(r_val)],
                                assoc: String::from("Output"),
                            });
                            self.cx.solve_obligations(self.bc.sema);
                            let res = self.cx.resolve_shallow(out_v);
                            if res != out_v {
                                return res;
                            }
                            // Keep pending projection when either operand is still an inference
                            // variable (e.g. `pixel_dx / container_size` where `Div::Output = f32`).
                            if matches!(
                                self.cx.node(self.cx.resolve_shallow(l_val)),
                                InferTy::Var(_)
                            ) || matches!(
                                self.cx.node(self.cx.resolve_shallow(r_val)),
                                InferTy::Var(_)
                            ) {
                                return res;
                            }
                            // Only fall back to `l_val` if `l_val` and `r_val` actually unify
                            // (e.g. generic arithmetic on same type without explicit impl).
                            let snap = self.cx.snapshot();
                            if self.cx.unify(self.bc.sema, l_val, r_val).is_ok() {
                                return l_val;
                            }
                            self.cx.rollback(snap);
                            return res;
                        }
                        let _ = self.cx.unify(self.bc.sema, l_val, r_val);
                        l_val
                    }
                    BinOpKind::Eq | BinOpKind::Ne => {
                        let snap = self.cx.snapshot_light();
                        if self.cx.unify(self.bc.sema, lt, rt).is_err() {
                            self.cx.rollback_light(snap);
                            if let Some(peq_tid) = self.bc.sema.core_trait_id("cmp", "PartialEq") {
                                self.cx.register(Obligation::Trait(
                                    super::traits::TraitPredicate {
                                        self_ty: lt,
                                        trait_id: peq_tid,
                                        args: alloc::vec![InferArg::Type(rt)],
                                        assoc_eqs: Vec::new(),
                                    },
                                ));
                                self.cx.solve_obligations(self.bc.sema);
                            }
                        }
                        self.cx.concrete(TY_BOOL)
                    }
                    BinOpKind::Lt | BinOpKind::Le | BinOpKind::Gt | BinOpKind::Ge => {
                        let _ = self.cx.unify(self.bc.sema, lt, rt);
                        self.cx.concrete(TY_BOOL)
                    }
                    BinOpKind::LogAnd | BinOpKind::LogOr => self.cx.concrete(TY_BOOL),
                    BinOpKind::Shl | BinOpKind::Shr => peel_num_ref(&mut self.cx, self.bc.sema, lt),
                }
            }
            ExprKind::AssertEq(ae) => {
                let lt = self.lower_value_expr(&ae.lhs, env);
                let rt = self.lower_value_expr(&ae.rhs, env);
                let snap = self.cx.snapshot_light();
                if self.cx.unify(self.bc.sema, lt, rt).is_err() {
                    self.cx.rollback_light(snap);
                    if let Some(peq_tid) = self.bc.sema.core_trait_id("cmp", "PartialEq") {
                        self.cx
                            .register(Obligation::Trait(super::traits::TraitPredicate {
                                self_ty: lt,
                                trait_id: peq_tid,
                                args: alloc::vec![InferArg::Type(rt)],
                                assoc_eqs: Vec::new(),
                            }));
                        self.cx.solve_obligations(self.bc.sema);
                    }
                }
                self.cx.concrete(TY_UNIT)
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let st_ty = start.as_deref().map(|s| self.lower_value_expr(s, env));
                let en_ty = end.as_deref().map(|e| self.lower_value_expr(e, env));
                let (range_name, bound_ty) = match (st_ty, en_ty, *inclusive) {
                    (Some(s), Some(e), false) => {
                        let _ = self.cx.unify(self.bc.sema, s, e);
                        ("Range", Some(s))
                    }
                    (Some(s), Some(e), true) => {
                        let _ = self.cx.unify(self.bc.sema, s, e);
                        ("RangeInclusive", Some(s))
                    }
                    (Some(s), None, _) => ("RangeFrom", Some(s)),
                    (None, Some(e), false) => ("RangeTo", Some(e)),
                    (None, Some(e), true) => ("RangeToInclusive", Some(e)),
                    (None, None, _) => ("RangeFull", None),
                };
                let path = [
                    String::new(),
                    String::from("core"),
                    String::from("ops"),
                    String::from(range_name),
                ];
                if let Some(bt) = bound_ty {
                    if let Some(gid) = self
                        .bc
                        .sema
                        .resolve_generic_type_path(&path, self.bc.mod_id)
                    {
                        self.cx.alloc(InferTy::Adt {
                            gid,
                            args: vec![InferArg::Type(bt)],
                        })
                    } else {
                        self.cx.fresh_ty_var()
                    }
                } else if let Some(ct) = self.bc.sema.resolve_type_path(&path, self.bc.mod_id, None)
                {
                    self.cx.concrete(ct)
                } else {
                    self.cx.fresh_ty_var()
                }
            }
            _ => {
                if !expr_mentions_env(expr, env)
                    && let Some(t) = self.bc.quick_infer_expr_ty(expr)
                {
                    self.cx.concrete(t)
                } else {
                    self.cx.fresh_ty_var()
                }
            }
        }
    }

    fn lower_block_value(
        &mut self,
        block: &'a Block,
        env: &BTreeMap<String, InferTyId>,
    ) -> InferTyId {
        if block.stmts.is_empty() {
            return match block.tail.as_deref() {
                Some(t) => self.lower_value_expr(t, env),
                None => self.cx.concrete(TY_UNIT),
            };
        }
        if self.budget == 0 {
            return self.cx.fresh_ty_var();
        }
        self.budget = self.budget.saturating_sub(1);
        let mut inner_env = env.clone();
        let mut empty_tracked = BTreeSet::new();
        self.collect_stmt_constraints(
            &block.stmts,
            None,
            None,
            &mut inner_env,
            &mut empty_tracked,
            0,
        );
        match block.tail.as_deref() {
            Some(t) => self.lower_value_expr(t, &inner_env),
            None => self.cx.fresh_ty_var(),
        }
    }
}
