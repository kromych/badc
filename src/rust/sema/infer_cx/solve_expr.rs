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
use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::super::{FnId, FnSig};
use super::traits::{Obligation, TraitPredicate};
use super::{InferArg, InferConst, InferCx, InferSubst, InferTy, InferTyId};

pub(crate) type ExprKey = usize;

#[inline]
pub(crate) fn expr_key(expr: &Expr) -> ExprKey {
    (expr as *const Expr) as usize
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SolvedExprHint {
    pub span: Span,
    pub expected_ty: Option<TypeId>,
    pub expected_closure_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
    pub generic_types: BTreeMap<String, TypeId>,
    pub generic_consts: BTreeMap<String, (i128, TypeId)>,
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
            is_fn_ptr: false,
        });
        return cx.materialize_fn_sig(sema, sig_id, span);
    }
    sema.sync_trait_impl_index();
    let mut all_bounds = bounds.clone();
    for b in &bounds {
        cx.expand_bound_supertraits(sema, rpit_ty, b, 0, &mut all_bounds);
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
                is_fn_ptr: false,
            });
            cx.obligations.push(Obligation::Trait(TraitPredicate {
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
        let et_id = solver.cx.concrete(et);
        solver.unify_arg_with_param(root_ty, et_id);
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
            is_fn_ptr: false,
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
            solver.cx.obligations.push(Obligation::Projection {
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
    solver.finalize_call_map()
}

/// Infers an incomplete `let` binding type (such as `vec![0]`, `Vec::new()`,
/// `MyMap::new()`, `vec![Point2D::new(x, y)]`, `None`, `[0; N]`) from downstream
/// statements using real function/method/trait signatures and alias expansion.
#[allow(clippy::too_many_arguments)]
pub(in crate::rust::sema) fn solve_local_binding_ty(
    bc: &mut BodyChecker<'_>,
    name: &str,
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
    let mut env: BTreeMap<String, InferTyId> = BTreeMap::new();
    env.insert(String::from(name), var_ty);
    let mut tracked = BTreeSet::new();
    tracked.insert(String::from(name));
    solver.collect_stmt_constraints(rem, tail, block_expected, &mut env, &mut tracked, 0);
    solver.solve_worklist();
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
        solver.cx.obligations.push(Obligation::Projection {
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

fn is_vec_macro_block(e: &Expr) -> Option<&Block> {
    let ExprKind::Block { block, .. } = &e.kind else {
        return None;
    };
    let tail = block.tail.as_deref()?;
    let is_vec_tmp = matches!(
        &tail.kind,
        ExprKind::Path { segs, args: __pa }
            if segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && matches!(segs[0].as_str(), "__v" | "__vec_lit" | "__vec_buf")
    );
    is_vec_tmp.then_some(block)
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

fn expr_mentions_env(expr: &Expr, env: &BTreeMap<String, InferTyId>) -> bool {
    if env.is_empty() {
        return false;
    }
    match &expr.kind {
        ExprKind::Path { segs, args } => {
            segs.len() == 1
                && args.parent_ty_args().is_empty()
                && args.ty_args().is_empty()
                && env.contains_key(&segs[0])
        }
        ExprKind::Field { base, .. }
        | ExprKind::Unary { expr: base, .. }
        | ExprKind::Try(base)
        | ExprKind::Cast { expr: base, .. } => expr_mentions_env(base, env),
        ExprKind::Index { base, index } => {
            expr_mentions_env(base, env) || expr_mentions_env(index, env)
        }
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs }
        | ExprKind::CompoundAssign { lhs, rhs, .. } => {
            expr_mentions_env(lhs, env) || expr_mentions_env(rhs, env)
        }
        ExprKind::Call { callee, args } => {
            expr_mentions_env(callee, env) || args.iter().any(|a| expr_mentions_env(a, env))
        }
        ExprKind::MethodCall(mc) => {
            expr_mentions_env(&mc.receiver, env)
                || mc.args.iter().any(|a| expr_mentions_env(a, env))
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => es.iter().any(|e| expr_mentions_env(e, env)),
        ExprKind::StructLit(se) => {
            se.fields.iter().any(|(_, fe)| expr_mentions_env(fe, env))
                || se
                    .base
                    .as_deref()
                    .is_some_and(|b| expr_mentions_env(b, env))
        }
        ExprKind::Block { block, .. } => block
            .tail
            .as_deref()
            .is_some_and(|t| expr_mentions_env(t, env)),
        ExprKind::Closure { body, .. } => expr_mentions_env(body, env),
        _ => false,
    }
}

fn expr_mentions_names(expr: &Expr, names: &BTreeSet<String>, depth: u32) -> bool {
    if names.is_empty() || depth > 48 {
        return false;
    }
    match &expr.kind {
        ExprKind::Path { segs, args } => {
            segs.len() == 1
                && args.parent_ty_args().is_empty()
                && args.ty_args().is_empty()
                && names.contains(&segs[0])
        }
        ExprKind::Field { base, .. }
        | ExprKind::Unary { expr: base, .. }
        | ExprKind::Try(base)
        | ExprKind::Cast { expr: base, .. } => expr_mentions_names(base, names, depth + 1),
        ExprKind::Index { base, index } => {
            expr_mentions_names(base, names, depth + 1)
                || expr_mentions_names(index, names, depth + 1)
        }
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs }
        | ExprKind::CompoundAssign { lhs, rhs, .. } => {
            expr_mentions_names(lhs, names, depth + 1) || expr_mentions_names(rhs, names, depth + 1)
        }
        ExprKind::Call { callee, args } => {
            expr_mentions_names(callee, names, depth + 1)
                || args
                    .iter()
                    .any(|a| expr_mentions_names(a, names, depth + 1))
        }
        ExprKind::MethodCall(mc) => {
            expr_mentions_names(&mc.receiver, names, depth + 1)
                || mc
                    .args
                    .iter()
                    .any(|a| expr_mentions_names(a, names, depth + 1))
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => {
            es.iter().any(|e| expr_mentions_names(e, names, depth + 1))
        }
        ExprKind::ArrayRepeat { value, count } => {
            expr_mentions_names(value, names, depth + 1)
                || expr_mentions_names(count, names, depth + 1)
        }
        ExprKind::StructLit(se) => {
            se.fields
                .iter()
                .any(|(_, fe)| expr_mentions_names(fe, names, depth + 1))
                || se
                    .base
                    .as_deref()
                    .is_some_and(|b| expr_mentions_names(b, names, depth + 1))
        }
        ExprKind::Block { block, .. }
        | ExprKind::ConstBlock(block)
        | ExprKind::Loop { body: block, .. } => block_mentions_names(block, names, depth + 1),
        ExprKind::TryBlock(tb) => block_mentions_names(&tb.body, names, depth + 1),
        ExprKind::Async(ae) => block_mentions_names(&ae.body, names, depth + 1),
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            expr_mentions_names(cond, names, depth + 1)
                || block_mentions_names(then_blk, names, depth + 1)
                || else_expr
                    .as_deref()
                    .is_some_and(|e| expr_mentions_names(e, names, depth + 1))
        }
        ExprKind::IfLet(il) => {
            expr_mentions_names(&il.scrutinee, names, depth + 1)
                || block_mentions_names(&il.then_blk, names, depth + 1)
                || il
                    .else_expr
                    .as_deref()
                    .is_some_and(|e| expr_mentions_names(e, names, depth + 1))
        }
        ExprKind::Let { scrutinee, .. } => expr_mentions_names(scrutinee, names, depth + 1),
        ExprKind::Match { scrutinee, arms } => {
            expr_mentions_names(scrutinee, names, depth + 1)
                || arms.iter().any(|arm| {
                    arm.guard
                        .as_ref()
                        .is_some_and(|g| expr_mentions_names(g, names, depth + 1))
                        || expr_mentions_names(&arm.body, names, depth + 1)
                })
        }
        ExprKind::While(wh) => {
            expr_mentions_names(&wh.cond, names, depth + 1)
                || block_mentions_names(&wh.body, names, depth + 1)
        }
        ExprKind::WhileLet(wl) => {
            expr_mentions_names(&wl.scrutinee, names, depth + 1)
                || block_mentions_names(&wl.body, names, depth + 1)
        }
        ExprKind::For(fe) => {
            expr_mentions_names(&fe.iter, names, depth + 1)
                || block_mentions_names(&fe.body, names, depth + 1)
        }
        ExprKind::Return { value } | ExprKind::Break { value, .. } => value
            .as_deref()
            .is_some_and(|v| expr_mentions_names(v, names, depth + 1)),
        ExprKind::Range { start, end, .. } => {
            start
                .as_deref()
                .is_some_and(|s| expr_mentions_names(s, names, depth + 1))
                || end
                    .as_deref()
                    .is_some_and(|e| expr_mentions_names(e, names, depth + 1))
        }
        ExprKind::Closure { body, .. } => expr_mentions_names(body, names, depth + 1),
        _ => false,
    }
}

fn stmts_mention_names(
    stmts: &[Stmt],
    tail: Option<&Expr>,
    names: &BTreeSet<String>,
    depth: u32,
) -> bool {
    if names.is_empty() || depth > 48 {
        return false;
    }
    for st in stmts {
        match &st.kind {
            StmtKind::Let(ls) => {
                if ls
                    .init
                    .as_ref()
                    .is_some_and(|ie| expr_mentions_names(ie, names, depth + 1))
                    || ls
                        .else_blk
                        .as_ref()
                        .is_some_and(|eb| block_mentions_names(eb, names, depth + 1))
                {
                    return true;
                }
            }
            StmtKind::Expr { expr, .. } => {
                if expr_mentions_names(expr, names, depth + 1) {
                    return true;
                }
            }
            StmtKind::Item(_) => {}
        }
    }
    tail.is_some_and(|t| expr_mentions_names(t, names, depth + 1))
}

fn block_mentions_names(block: &Block, names: &BTreeSet<String>, depth: u32) -> bool {
    stmts_mention_names(&block.stmts, block.tail.as_deref(), names, depth)
}

fn collect_pat_names(pat: &Pat, out: &mut BTreeSet<String>) {
    match &pat.kind {
        PatKind::Ident { name, subpat, .. } => {
            out.insert(name.clone());
            if let Some(sp) = subpat {
                collect_pat_names(sp, out);
            }
        }
        PatKind::Ref { inner, .. } => collect_pat_names(inner, out),
        PatKind::Tuple { elems: ps, .. } | PatKind::Or(ps) => {
            for p in ps {
                collect_pat_names(p, out);
            }
        }
        PatKind::TupleStruct(ts) => {
            for p in &ts.elems {
                collect_pat_names(p, out);
            }
        }
        PatKind::Slice(sp) => {
            for p in &sp.prefix {
                collect_pat_names(p, out);
            }
            if let Some(Some(rname)) = &sp.rest {
                out.insert(rname.clone());
            }
            for p in &sp.suffix {
                collect_pat_names(p, out);
            }
        }
        PatKind::Struct(sp) => {
            for fp in &sp.fields {
                collect_pat_names(&fp.pat, out);
            }
        }
        _ => {}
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
    visited_closures: BTreeSet<ExprKey>,
    record_spans: bool,
    pub(super) had_conflict: bool,
    pub(super) deref_checks: Vec<(InferTyId, InferTyId)>,
    pub(super) try_err_constraints: Vec<(InferTyId, InferTyId)>,
    current_fn_ret: Option<InferTyId>,
    expr_tys: Vec<(ExprKey, Span, InferTyId)>,
    call_substs: Vec<(ExprKey, Span, InferSubst)>,
    budget: usize,
}

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    fn new(bc: &'a mut BodyChecker<'b>) -> Self {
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
            budget: 2048,
        }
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

    fn record_expr(&mut self, key: ExprKey, span: Span, ty: InferTyId) -> InferTyId {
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

    pub(super) fn constrain_by_opaque(
        &mut self,
        actual: InferTyId,
        bounds: &[TraitPredicate],
        fn_sig: Option<&(Vec<InferTyId>, InferTyId)>,
    ) {
        for b in bounds {
            self.cx.obligations.push(Obligation::Trait(TraitPredicate {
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
                is_fn_ptr: false,
            });
            if self.cx.unify(self.bc.sema, actual, sig_id).is_err() {
                self.had_conflict = true;
            }
        }
    }

    fn finalize_call_map(mut self) -> SolvedCallMap {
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
        if self.had_conflict {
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
                        generic_types: BTreeMap::new(),
                        generic_consts: BTreeMap::new(),
                    });
            }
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
                if self.budget > 0 && param_tys.iter().all(|&pt| !self.cx.has_unresolved_var(pt)) {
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

    fn solve_worklist(&mut self) {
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

    fn bind_pat_into_env(
        &mut self,
        pat: &Pat,
        ty: InferTyId,
        env: &mut BTreeMap<String, InferTyId>,
    ) {
        self.bind_pat_with_mode(pat, ty, None, env);
    }

    fn bind_pat_with_mode(
        &mut self,
        pat: &Pat,
        ty: InferTyId,
        default_mode: Option<bool>,
        env: &mut BTreeMap<String, InferTyId>,
    ) {
        let mut eff_ty = self.cx.resolve_shallow(ty);
        let peel_refs = |cx: &mut InferCx,
                         sema: &crate::rust::sema::Sema,
                         mut t: InferTyId|
         -> (InferTyId, Option<bool>) {
            let mut ref_mut = None;
            while let Some((m, inner)) = match cx.node(t).clone() {
                InferTy::Ref { mutable, inner } => Some((mutable, cx.resolve_shallow(inner))),
                InferTy::Concrete(ct) => match *sema.types.get(ct) {
                    TypeKind::Ref { mutable, inner } => Some((mutable, cx.concrete(inner))),
                    _ => None,
                },
                _ => None,
            } {
                ref_mut = Some(match ref_mut {
                    Some(prev) => prev && m,
                    None => m,
                });
                t = inner;
            }
            (t, ref_mut)
        };
        let combine_mode = |prev: Option<bool>, peeled: Option<bool>| -> Option<bool> {
            match (prev, peeled) {
                (Some(a), Some(b)) => Some(a && b),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            }
        };
        match &pat.kind {
            PatKind::Ident {
                name,
                is_mut,
                by_ref,
                subpat,
            } => {
                if subpat.is_none() {
                    let segs = [name.clone()];
                    let is_unit_or_const = self
                        .bc
                        .sema
                        .resolve_enum_variant_path(&segs, self.bc.mod_id, self.bc.self_ty)
                        .is_some()
                        || self
                            .bc
                            .sema
                            .resolve_generic_enum_variant_path(&segs, self.bc.mod_id)
                            .is_some()
                        || self
                            .bc
                            .sema
                            .resolve_const_path(&segs, self.bc.mod_id, self.bc.self_ty)
                            .is_some()
                        || self
                            .bc
                            .sema
                            .resolve_type_path(&segs, self.bc.mod_id, self.bc.self_ty)
                            .is_some_and(|st| {
                                matches!(self.bc.sema.types.get(st), TypeKind::Struct(sd) if sd.fields.is_empty())
                            });
                    if is_unit_or_const {
                        return;
                    }
                }
                let bound_ty = if *by_ref {
                    self.cx.alloc(InferTy::Ref {
                        mutable: *is_mut,
                        inner: ty,
                    })
                } else if let Some(m) = default_mode {
                    self.cx.alloc(InferTy::Ref {
                        mutable: m,
                        inner: ty,
                    })
                } else {
                    ty
                };
                env.insert(name.clone(), bound_ty);
                if let Some(sp) = subpat {
                    self.bind_pat_with_mode(sp, ty, default_mode, env);
                }
            }
            PatKind::Tuple {
                elems,
                rest_pos: None,
            } => {
                let (inner, peeled) = peel_refs(&mut self.cx, self.bc.sema, eff_ty);
                eff_ty = inner;
                let next_mode = combine_mode(default_mode, peeled);
                let elem_vars: Vec<InferTyId> =
                    (0..elems.len()).map(|_| self.cx.fresh_ty_var()).collect();
                let tup = self.cx.alloc(InferTy::Tuple(elem_vars.clone()));
                let _ = self.cx.unify(self.bc.sema, eff_ty, tup);
                for (p, et) in elems.iter().zip(elem_vars) {
                    self.bind_pat_with_mode(p, et, next_mode, env);
                }
            }
            PatKind::Ref { mutable, inner } => {
                let inner_v = self.cx.fresh_ty_var();
                let ref_ty = self.cx.alloc(InferTy::Ref {
                    mutable: *mutable,
                    inner: inner_v,
                });
                let _ = self.cx.unify(self.bc.sema, ty, ref_ty);
                self.bind_pat_with_mode(inner, inner_v, None, env);
            }
            PatKind::Slice(sp) => {
                let (inner, peeled) = peel_refs(&mut self.cx, self.bc.sema, eff_ty);
                eff_ty = inner;
                let next_mode = combine_mode(default_mode, peeled);
                if sp.rest.is_none() {
                    let elem_v = self.cx.fresh_ty_var();
                    let arr_ty = self.cx.alloc(InferTy::Array {
                        elem: elem_v,
                        len: InferConst::Concrete((sp.prefix.len() + sp.suffix.len()) as i128),
                    });
                    let _ = self.cx.unify(self.bc.sema, eff_ty, arr_ty);
                    for p in sp.prefix.iter().chain(sp.suffix.iter()) {
                        self.bind_pat_with_mode(p, elem_v, next_mode, env);
                    }
                }
            }
            PatKind::TupleStruct(ts) => {
                let (inner, peeled) = peel_refs(&mut self.cx, self.bc.sema, eff_ty);
                eff_ty = inner;
                let next_mode = combine_mode(default_mode, peeled);
                if let Some((raw_gid, vidx)) = self
                    .bc
                    .sema
                    .resolve_generic_enum_variant_path(&ts.path, self.bc.mod_id)
                {
                    let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
                    let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
                    if let GenericTypeKind::Enum(ed) = &tpl.kind
                        && let Some(v) = ed.variants.get(vidx)
                        && let StructKind::Tuple(tfs) = &v.kind
                    {
                        let mut subst = InferSubst::default();
                        let mut adt_args = Vec::with_capacity(tpl.generics.len());
                        for gp in &tpl.generics {
                            match gp {
                                GenericParam::Type(tp) => {
                                    let tv = self.cx.fresh_ty_var();
                                    subst.types.insert(tp.name.clone(), tv);
                                    adt_args.push(InferArg::Type(tv));
                                }
                                GenericParam::Const(cp) => {
                                    let cv = self.cx.fresh_const_var();
                                    subst.consts.insert(cp.name.clone(), cv);
                                    adt_args.push(InferArg::Const(cv));
                                }
                            }
                        }
                        let adt_ty = self.cx.alloc(InferTy::Adt {
                            gid,
                            args: adt_args,
                        });
                        if self.cx.unify(self.bc.sema, eff_ty, adt_ty).is_ok() {
                            for (p, tf) in ts.elems.iter().zip(tfs.iter()) {
                                let ft = self.cx.lower_type_expr(
                                    self.bc.sema,
                                    &tf.ty,
                                    tpl.mod_id,
                                    Some(adt_ty),
                                    &subst,
                                );
                                self.bind_pat_with_mode(p, ft, next_mode, env);
                            }
                        }
                    }
                } else if let Some((ety, vidx)) = self.bc.sema.resolve_enum_variant_path(
                    &ts.path,
                    self.bc.mod_id,
                    self.bc.self_ty,
                ) && let TypeKind::Enum(et) = self.bc.sema.types.get(ety).clone()
                    && let Some(v) = et.variants.get(vidx)
                {
                    for (p, f) in ts.elems.iter().zip(v.fields.iter()) {
                        let ft = self.cx.concrete(f.ty);
                        self.bind_pat_with_mode(p, ft, next_mode, env);
                    }
                } else if let Some(sty) =
                    self.bc
                        .sema
                        .resolve_type_path(&ts.path, self.bc.mod_id, self.bc.self_ty)
                    && let TypeKind::Struct(st) = self.bc.sema.types.get(sty).clone()
                {
                    for (p, f) in ts.elems.iter().zip(st.fields.iter()) {
                        let ft = self.cx.concrete(f.ty);
                        self.bind_pat_with_mode(p, ft, next_mode, env);
                    }
                } else if let Some(raw_gid) = self
                    .bc
                    .sema
                    .resolve_generic_type_path(&ts.path, self.bc.mod_id)
                {
                    let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
                    let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
                    if let GenericTypeKind::Struct(sd) = &tpl.kind
                        && let StructKind::Tuple(tfs) = &sd.kind
                    {
                        let mut subst = InferSubst::default();
                        let mut adt_args = Vec::with_capacity(tpl.generics.len());
                        for gp in &tpl.generics {
                            match gp {
                                GenericParam::Type(tp) => {
                                    let tv = self.cx.fresh_ty_var();
                                    subst.types.insert(tp.name.clone(), tv);
                                    adt_args.push(InferArg::Type(tv));
                                }
                                GenericParam::Const(cp) => {
                                    let cv = self.cx.fresh_const_var();
                                    subst.consts.insert(cp.name.clone(), cv);
                                    adt_args.push(InferArg::Const(cv));
                                }
                            }
                        }
                        let adt_ty = self.cx.alloc(InferTy::Adt {
                            gid,
                            args: adt_args,
                        });
                        if self.cx.unify(self.bc.sema, eff_ty, adt_ty).is_ok() {
                            for (p, tf) in ts.elems.iter().zip(tfs.iter()) {
                                let ft = self.cx.lower_type_expr(
                                    self.bc.sema,
                                    &tf.ty,
                                    tpl.mod_id,
                                    Some(adt_ty),
                                    &subst,
                                );
                                self.bind_pat_with_mode(p, ft, next_mode, env);
                            }
                        }
                    }
                }
            }
            PatKind::Struct(sp) => {
                let (inner, peeled) = peel_refs(&mut self.cx, self.bc.sema, eff_ty);
                let next_mode = combine_mode(default_mode, peeled);
                if let InferTy::Concrete(sty) = *self.cx.node(inner)
                    && let TypeKind::Struct(st) = self.bc.sema.types.get(sty).clone()
                {
                    for fp in &sp.fields {
                        if let Some(f) = st.fields.iter().find(|f| f.name == fp.name) {
                            let ft = self.cx.concrete(f.ty);
                            self.bind_pat_with_mode(&fp.pat, ft, next_mode, env);
                        }
                    }
                } else if let Some((ety, vidx)) = self.bc.sema.resolve_enum_variant_path(
                    &sp.path,
                    self.bc.mod_id,
                    self.bc.self_ty,
                ) && let TypeKind::Enum(et) = self.bc.sema.types.get(ety).clone()
                    && let Some(v) = et.variants.get(vidx)
                {
                    for fp in &sp.fields {
                        if let Some(f) = v.fields.iter().find(|f| f.name == fp.name) {
                            let ft = self.cx.concrete(f.ty);
                            self.bind_pat_with_mode(&fp.pat, ft, next_mode, env);
                        }
                    }
                } else if let Some(sty) =
                    self.bc
                        .sema
                        .resolve_type_path(&sp.path, self.bc.mod_id, self.bc.self_ty)
                    && let TypeKind::Struct(st) = self.bc.sema.types.get(sty).clone()
                {
                    for fp in &sp.fields {
                        if let Some(f) = st.fields.iter().find(|f| f.name == fp.name) {
                            let ft = self.cx.concrete(f.ty);
                            self.bind_pat_with_mode(&fp.pat, ft, next_mode, env);
                        }
                    }
                }
            }
            PatKind::Lit(lp) => {
                let lt = match lp.as_ref() {
                    LitPat::Int { suffix: None, .. } => self.cx.fresh_int_var(),
                    LitPat::Int {
                        suffix: Some(s), ..
                    } => self.cx.concrete(self.bc.sema.int_suffix_to_type(*s)),
                    LitPat::Float { suffix: None, .. } => self.cx.fresh_float_var(),
                    LitPat::Float {
                        suffix: Some(s), ..
                    } => self.cx.concrete(match s {
                        FloatSuffix::F32 => TY_F32,
                        FloatSuffix::F64 => TY_F64,
                    }),
                    LitPat::Bool(_) => self.cx.concrete(TY_BOOL),
                    LitPat::Char(_) => self.cx.concrete(TY_CHAR),
                    LitPat::Byte(_) => self.cx.concrete(TY_U8),
                    LitPat::Str(_) => self.cx.concrete(TY_STR_REF),
                    LitPat::ByteStr(bytes) => {
                        let arr = self.bc.sema.types.intern_array(TY_U8, bytes.len() as u64);
                        let r = self.bc.sema.types.intern_ref(false, arr);
                        self.cx.concrete(r)
                    }
                };
                let _ = self.cx.unify(self.bc.sema, eff_ty, lt);
            }
            _ => {}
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

    fn lower_call_in_env(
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
                let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                for (idx, gp) in tpl.decl.generics.iter().enumerate() {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let v = if let Some(GenericArg::Type(ate)) = ty_args.get(idx) {
                                self.cx.lower_type_expr(
                                    self.bc.sema,
                                    ate,
                                    self.bc.mod_id,
                                    cur_self,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx
                                    .fresh_ty_var_for_param(__tp, &tpl.decl.where_trait_bounds)
                            };
                            subst.types.insert(__tp.name.clone(), v);
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            let c = if let Some(GenericArg::Const(ace)) = ty_args.get(idx) {
                                self.cx.lower_const_expr(
                                    self.bc.sema,
                                    ace,
                                    self.bc.mod_id,
                                    &InferSubst::default(),
                                )
                            } else {
                                self.cx.fresh_const_var()
                            };
                            subst.consts.insert(name.clone(), c);
                        }
                    }
                }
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
        if let Some(tid) = trait_method_tid
            && !args.is_empty()
        {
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
                && let Some(FnParam::SelfParam { is_ref, .. }) = fdecl.params.first()
                && fdecl.params.len() == args.len()
            {
                let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                let raw_self = self.lower_value_expr(&args[0], env);
                let self_ty = if *is_ref {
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
                for (idx, gp) in fdecl.generics.iter().enumerate() {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = if let Some(GenericArg::Type(ate)) = ty_args.get(idx) {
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
                        }
                        GenericParam::Const(cp) => {
                            let c = if let Some(GenericArg::Const(ace)) = ty_args.get(idx) {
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
                        }
                    }
                }
                self.cx.obligations.push(Obligation::Trait(TraitPredicate {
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
                for (arg_e, p) in args.iter().skip(1).zip(fdecl.params.iter().skip(1)) {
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
                for (arg_e, &pt) in args.iter().zip(sig.params.iter()) {
                    let a_ty = self.lower_value_expr(arg_e, env);
                    let pt_id = self.cx.concrete(pt);
                    self.unify_arg_with_param(a_ty, pt_id);
                }
                return Some(self.lower_fn_sig_ret(fid, &sig));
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
                for (arg_e, &pt) in args.iter().zip(sig.params.iter()) {
                    let a_ty = self.lower_value_expr(arg_e, env);
                    let pt_id = self.cx.concrete(pt);
                    self.unify_arg_with_param(a_ty, pt_id);
                }
                return Some(self.cx.concrete(sig.ret));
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
        let (imp_mod, imp_block, fdecl, fn_mod) = if let Some((_, imp, fdecl, _)) = self
            .bc
            .sema
            .find_generic_impl_for_type_template(gid, method)
        {
            (imp.mod_id, imp.block, fdecl, imp.mod_id)
        } else {
            self.bc.sema.sync_trait_impl_index();
            let mut found_trait: Option<(usize, alloc::rc::Rc<ImplBlock>, FnDecl, usize)> = None;
            let mut multi = false;
            if let Some((b0, b1, _)) = self.bc.sema.trait_impl_method_index.get(method).cloned() {
                for ti_idx in b0.into_iter().chain(b1) {
                    let ti = &self.bc.sema.trait_impls[ti_idx];
                    let target_matches = match &ti.block.target.kind {
                        TypeExprKind::Path { segs, .. } => self
                            .bc
                            .sema
                            .resolve_generic_type_path(segs, ti.mod_id)
                            .is_some_and(|g| self.bc.sema.unwrap_generic_type_alias(g) == gid),
                        _ => false,
                    };
                    if !target_matches {
                        continue;
                    }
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
                    if found_trait.is_some() {
                        multi = true;
                        break;
                    }
                    found_trait = Some((ti.mod_id, alloc::rc::Rc::clone(&ti.block), fd, fmod));
                }
            }
            if multi {
                return None;
            }
            found_trait?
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
        for (arg_e, pte) in args.iter().zip(param_tes.iter()) {
            let pt = self
                .cx
                .lower_type_expr(self.bc.sema, pte, fn_mod, Some(self_infer), &subst);
            let at = self.lower_value_expr(arg_e, env);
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

    fn lower_local_var(&mut self, vname: &str, lty: TypeId) -> InferTyId {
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
        let ty = self.lower_value_expr_inner(expr, env);
        self.record_expr(expr_key(expr), expr.span, ty)
    }

    fn lower_value_expr_inner(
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
                                    let cv = if let Some(GenericArg::Const(ace)) =
                                        __pa.ty_args().get(idx)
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
                            self.cx.obligations.push(Obligation::Projection {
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
                let ret_for_try = self.current_fn_ret.or_else(|| {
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
                        self.cx.obligations.push(Obligation::Projection {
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
                    is_fn_ptr: false,
                })
            }
            ExprKind::Array(es) => {
                let elem_ty = self.cx.fresh_ty_var();
                for e in es {
                    let et = self.lower_value_expr(e, env);
                    let _ = self.cx.unify(self.bc.sema, elem_ty, et);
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
                    ExprKind::Call { .. } | ExprKind::MethodCall(_) | ExprKind::Closure { .. }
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
                        let ret_v = self.cx.fresh_ty_var();
                        let sig_id = self.cx.alloc(InferTy::FnSig {
                            params: arg_tys,
                            ret: ret_v,
                            is_fn_ptr: false,
                        });
                        if self.cx.unify(self.bc.sema, callee_ty, sig_id).is_ok() {
                            self.drain_ready_closures();
                            return ret_v;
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
                then_blk,
                else_expr,
                ..
            } => {
                let t1 = if then_blk.tail.is_some() {
                    Some(self.lower_block_value(then_blk, env))
                } else {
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
                    self.cx.obligations.push(Obligation::Projection {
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
                                    InferTy::Var(_) => true,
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
                            self.cx.obligations.push(Obligation::Projection {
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
                    BinOpKind::Eq
                    | BinOpKind::Ne
                    | BinOpKind::Lt
                    | BinOpKind::Le
                    | BinOpKind::Gt
                    | BinOpKind::Ge => {
                        let _ = self.cx.unify(self.bc.sema, lt, rt);
                        self.cx.concrete(TY_BOOL)
                    }
                    BinOpKind::LogAnd | BinOpKind::LogOr => self.cx.concrete(TY_BOOL),
                    BinOpKind::Shl | BinOpKind::Shr => peel_num_ref(&mut self.cx, self.bc.sema, lt),
                }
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

    fn collect_expr_constraints(
        &mut self,
        expr: &'a Expr,
        env: &mut BTreeMap<String, InferTyId>,
        tracked: &BTreeSet<String>,
        depth: u32,
    ) {
        if depth > 32 || self.budget == 0 {
            return;
        }
        match &expr.kind {
            ExprKind::Call { args, .. } => {
                let _ = self.lower_call_in_env(expr, env);
                self.cx.solve_obligations(self.bc.sema);
                self.drain_ready_closures();
                for a in args {
                    if matches!(a.kind, ExprKind::Closure { .. })
                        && self.visited_closures.contains(&expr_key(a))
                    {
                        continue;
                    }
                    self.collect_expr_constraints(a, env, tracked, depth + 1);
                }
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref();
                let rty = self.lower_value_expr(receiver, env);
                let _ = self.unify_method_call(
                    rty,
                    method,
                    ty_args,
                    args,
                    env,
                    expr_key(expr),
                    expr.span,
                );
                self.cx.solve_obligations(self.bc.sema);
                self.drain_ready_closures();
                self.collect_expr_constraints(receiver, env, tracked, depth + 1);
                for a in args {
                    if matches!(a.kind, ExprKind::Closure { .. })
                        && self.visited_closures.contains(&expr_key(a))
                    {
                        continue;
                    }
                    self.collect_expr_constraints(a, env, tracked, depth + 1);
                }
            }
            ExprKind::Index { base, index } => {
                let _ = self.lower_value_expr(expr, env);
                self.collect_expr_constraints(base, env, tracked, depth + 1);
                self.collect_expr_constraints(index, env, tracked, depth + 1);
            }
            ExprKind::Try(inner)
            | ExprKind::Unary { expr: inner, .. }
            | ExprKind::Cast { expr: inner, .. }
            | ExprKind::Field { base: inner, .. } => {
                self.collect_expr_constraints(inner, env, tracked, depth + 1);
            }
            ExprKind::Let { pat, scrutinee } => {
                let sty = self.lower_value_expr(scrutinee, env);
                self.collect_expr_constraints(scrutinee, env, tracked, depth + 1);
                self.bind_pat_into_env(pat, sty, env);
            }
            ExprKind::Binary { lhs, rhs, op } => {
                if !matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
                    let _ = self.lower_value_expr(expr, env);
                }
                self.collect_expr_constraints(lhs, env, tracked, depth + 1);
                self.collect_expr_constraints(rhs, env, tracked, depth + 1);
            }
            ExprKind::Assign { lhs, rhs } => {
                let lt = self.lower_value_expr(lhs, env);
                let rt = self.lower_value_expr(rhs, env);
                self.unify_arg_with_param(rt, lt);
                self.collect_expr_constraints(lhs, env, tracked, depth + 1);
                self.collect_expr_constraints(rhs, env, tracked, depth + 1);
            }
            ExprKind::CompoundAssign { lhs, rhs, .. } => {
                let lt = self.lower_value_expr(lhs, env);
                let rt = self.lower_value_expr(rhs, env);
                let _ = self.cx.unify(self.bc.sema, lt, rt);
                self.collect_expr_constraints(lhs, env, tracked, depth + 1);
                self.collect_expr_constraints(rhs, env, tracked, depth + 1);
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                let mut inner_env = env.clone();
                let mut inner_tracked = tracked.clone();
                self.collect_stmt_constraints(
                    &block.stmts,
                    block.tail.as_deref(),
                    None,
                    &mut inner_env,
                    &mut inner_tracked,
                    depth + 1,
                );
            }
            ExprKind::While(__wh) => {
                let WhileExpr {
                    cond, body: block, ..
                } = __wh.as_ref();
                let mut inner_env = env.clone();
                let mut inner_tracked = tracked.clone();
                self.collect_expr_constraints(cond, &mut inner_env, &inner_tracked, depth + 1);
                self.collect_stmt_constraints(
                    &block.stmts,
                    block.tail.as_deref(),
                    None,
                    &mut inner_env,
                    &mut inner_tracked,
                    depth + 1,
                );
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    pat,
                    scrutinee,
                    body: block,
                    ..
                } = __wl.as_ref();
                let sty = self.lower_value_expr(scrutinee, env);
                self.collect_expr_constraints(scrutinee, env, tracked, depth + 1);
                let mut inner_env = env.clone();
                let mut inner_tracked = tracked.clone();
                self.bind_pat_into_env(pat, sty, &mut inner_env);
                if !inner_tracked.is_empty() && expr_mentions_names(scrutinee, &inner_tracked, 0) {
                    collect_pat_names(pat, &mut inner_tracked);
                }
                self.collect_stmt_constraints(
                    &block.stmts,
                    block.tail.as_deref(),
                    None,
                    &mut inner_env,
                    &mut inner_tracked,
                    depth + 1,
                );
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat,
                    iter,
                    body: block,
                    ..
                } = __fe.as_ref();
                self.collect_expr_constraints(iter, env, tracked, depth + 1);
                let mut inner_env = env.clone();
                let mut inner_tracked = tracked.clone();
                let iter_ty = self.lower_value_expr(iter, env);
                let iter_res = self.cx.resolve_shallow(iter_ty);
                let elem_ty = match self.cx.node(iter_res).clone() {
                    InferTy::Ref { mutable, inner } => {
                        let ir = self.cx.resolve_shallow(inner);
                        match self.cx.node(ir).clone() {
                            InferTy::Slice(el) | InferTy::Array { elem: el, .. } => {
                                Some(self.cx.alloc(InferTy::Ref { mutable, inner: el }))
                            }
                            _ => None,
                        }
                    }
                    InferTy::Array { elem, .. } => Some(elem),
                    _ => {
                        let mut solved_item = None;
                        if let Some(it_tid) = self.bc.sema.core_trait_id("iter", "Iterator") {
                            let snap = self.cx.snapshot();
                            let item_v = self.cx.fresh_ty_var();
                            self.cx.obligations.push(Obligation::Projection {
                                target: item_v,
                                self_ty: iter_ty,
                                trait_id: Some(it_tid),
                                trait_args: Vec::new(),
                                assoc: String::from("Item"),
                            });
                            self.cx.solve_obligations(self.bc.sema);
                            if self.cx.resolve_shallow(item_v) != item_v {
                                solved_item = Some(self.cx.resolve_shallow(item_v));
                            } else {
                                self.cx.rollback(snap);
                            }
                        }
                        if solved_item.is_none()
                            && let Some(ii_tid) = self.bc.sema.core_trait_id("iter", "IntoIterator")
                        {
                            let item_v = self.cx.fresh_ty_var();
                            self.cx.obligations.push(Obligation::Projection {
                                target: item_v,
                                self_ty: iter_ty,
                                trait_id: Some(ii_tid),
                                trait_args: Vec::new(),
                                assoc: String::from("Item"),
                            });
                            self.cx.solve_obligations(self.bc.sema);
                            solved_item = Some(self.cx.resolve_shallow(item_v));
                        }
                        solved_item
                    }
                };
                if let Some(et) = elem_ty {
                    self.bind_pat_into_env(pat, et, &mut inner_env);
                    if !inner_tracked.is_empty() && expr_mentions_names(iter, &inner_tracked, 0) {
                        collect_pat_names(pat, &mut inner_tracked);
                    }
                }
                self.collect_stmt_constraints(
                    &block.stmts,
                    block.tail.as_deref(),
                    None,
                    &mut inner_env,
                    &mut inner_tracked,
                    depth + 1,
                );
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let mut inner_env = env.clone();
                let mut inner_tracked = tracked.clone();
                self.collect_expr_constraints(cond, &mut inner_env, &inner_tracked, depth + 1);
                if !inner_tracked.is_empty() && expr_mentions_names(cond, &inner_tracked, 0) {
                    for k in inner_env.keys() {
                        if !env.contains_key(k) {
                            inner_tracked.insert(k.clone());
                        }
                    }
                }
                self.collect_stmt_constraints(
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    None,
                    &mut inner_env,
                    &mut inner_tracked,
                    depth + 1,
                );
                if let Some(ee) = else_expr {
                    let next_depth = if matches!(ee.kind, ExprKind::If { .. } | ExprKind::IfLet(_))
                    {
                        depth
                    } else {
                        depth + 1
                    };
                    self.collect_expr_constraints(ee, env, tracked, next_depth);
                }
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                let sty = self.lower_value_expr(scrutinee, env);
                self.collect_expr_constraints(scrutinee, env, tracked, depth + 1);
                let mut inner_env = env.clone();
                let mut inner_tracked = tracked.clone();
                self.bind_pat_into_env(pat, sty, &mut inner_env);
                if !inner_tracked.is_empty() && expr_mentions_names(scrutinee, &inner_tracked, 0) {
                    collect_pat_names(pat, &mut inner_tracked);
                }
                self.collect_stmt_constraints(
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    None,
                    &mut inner_env,
                    &mut inner_tracked,
                    depth + 1,
                );
                if let Some(ee) = else_expr {
                    let next_depth = if matches!(ee.kind, ExprKind::If { .. } | ExprKind::IfLet(_))
                    {
                        depth
                    } else {
                        depth + 1
                    };
                    self.collect_expr_constraints(ee, env, tracked, next_depth);
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                let sty = self.lower_value_expr(scrutinee, env);
                self.collect_expr_constraints(scrutinee, env, tracked, depth + 1);
                let scrut_tracked =
                    !tracked.is_empty() && expr_mentions_names(scrutinee, tracked, 0);
                for arm in arms {
                    let mut arm_env = env.clone();
                    let mut arm_tracked = tracked.clone();
                    self.bind_pat_into_env(&arm.pat, sty, &mut arm_env);
                    if scrut_tracked {
                        collect_pat_names(&arm.pat, &mut arm_tracked);
                    }
                    if let Some(g) = &arm.guard {
                        self.collect_expr_constraints(g, &mut arm_env, &arm_tracked, depth + 1);
                    }
                    self.collect_expr_constraints(&arm.body, &mut arm_env, &arm_tracked, depth + 1);
                }
            }
            ExprKind::StructLit(se) => {
                let _ = self.lower_value_expr(expr, env);
                for (_, fe) in &se.fields {
                    self.collect_expr_constraints(fe, env, tracked, depth + 1);
                }
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for el in es {
                    self.collect_expr_constraints(el, env, tracked, depth + 1);
                }
            }
            ExprKind::Return { value: Some(v) } => {
                self.collect_expr_constraints(v, env, tracked, depth + 1);
                if let Some(fret) = self.current_fn_ret {
                    let vt = self.lower_value_expr(v, env);
                    self.unify_arg_with_param(vt, fret);
                }
            }
            ExprKind::Break { value: Some(v), .. } => {
                self.collect_expr_constraints(v, env, tracked, depth + 1);
            }
            ExprKind::Closure { body, .. } => {
                let mut cenv = env.clone();
                self.collect_expr_constraints(body, &mut cenv, tracked, depth + 1);
            }
            _ => {}
        }
    }

    fn collect_stmt_constraints(
        &mut self,
        stmts: &'a [Stmt],
        tail: Option<&'a Expr>,
        block_expected: Option<TypeId>,
        env: &mut BTreeMap<String, InferTyId>,
        tracked: &mut BTreeSet<String>,
        depth: u32,
    ) {
        if depth > 32 || self.budget == 0 {
            return;
        }
        let prune = !tracked.is_empty();
        if prune && !stmts_mention_names(stmts, tail, tracked, 0) {
            return;
        }
        for st in stmts {
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt {
                        pat,
                        ty,
                        init,
                        else_blk,
                    } = __ls.as_ref();
                    let mut ie_mentions = !prune;
                    let eff_ty = if let Some(ie) = init {
                        ie_mentions = !prune || expr_mentions_names(ie, tracked, 0);
                        let val_ty = self.lower_value_expr(ie, env);
                        if ie_mentions
                            && matches!(
                                ie.kind,
                                ExprKind::Block { .. }
                                    | ExprKind::If { .. }
                                    | ExprKind::IfLet(_)
                                    | ExprKind::Match { .. }
                                    | ExprKind::Loop { .. }
                                    | ExprKind::While(_)
                                    | ExprKind::WhileLet(_)
                                    | ExprKind::For(_)
                            )
                        {
                            self.collect_expr_constraints(ie, env, tracked, depth + 1);
                        }
                        if let Some(ann_te) = ty {
                            let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                            let ann_ty = self.cx.lower_type_expr(
                                self.bc.sema,
                                ann_te,
                                self.bc.mod_id,
                                cur_self,
                                &InferSubst::default(),
                            );
                            let _ = self.cx.unify(self.bc.sema, val_ty, ann_ty);
                            ann_ty
                        } else {
                            val_ty
                        }
                    } else if let Some(ann_te) = ty {
                        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                        self.cx.lower_type_expr(
                            self.bc.sema,
                            ann_te,
                            self.bc.mod_id,
                            cur_self,
                            &InferSubst::default(),
                        )
                    } else {
                        self.cx.fresh_ty_var()
                    };
                    self.bind_pat_into_env(pat, eff_ty, env);
                    if prune {
                        if ie_mentions || self.cx.has_unresolved_var(eff_ty) {
                            collect_pat_names(pat, tracked);
                        } else {
                            let mut shadowed = BTreeSet::new();
                            collect_pat_names(pat, &mut shadowed);
                            for name in shadowed {
                                tracked.remove(&name);
                            }
                        }
                    }
                    if let Some(eb) = else_blk
                        && (!prune || block_mentions_names(eb, tracked, 0))
                    {
                        let mut eb_env = env.clone();
                        let mut eb_tracked = tracked.clone();
                        self.collect_stmt_constraints(
                            &eb.stmts,
                            eb.tail.as_deref(),
                            None,
                            &mut eb_env,
                            &mut eb_tracked,
                            depth + 1,
                        );
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if !prune || expr_mentions_names(expr, tracked, 0) {
                        self.collect_expr_constraints(expr, env, tracked, depth + 1);
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        if let Some(t) = tail {
            if let Some(exp) = block_expected
                && exp != TY_UNIT
            {
                if !prune || expr_mentions_names(t, tracked, 0) {
                    let tail_ty = self.lower_value_expr(t, env);
                    let exp_id = self.cx.concrete(exp);
                    self.unify_arg_with_param(tail_ty, exp_id);
                }
            } else if !prune || expr_mentions_names(t, tracked, 0) {
                self.collect_expr_constraints(t, env, tracked, depth + 1);
            }
        }
    }
}
