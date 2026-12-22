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
use super::super::generics::{GenericTypeId, SubstEnv};
use super::traits::{Obligation, TraitPredicate};
use super::{InferArg, InferConst, InferCx, InferSubst, InferTy, InferTyId};

#[derive(Debug, Clone, Default)]
pub(crate) struct SolvedExprHint {
    pub expected_ty: Option<TypeId>,
    pub expected_closure_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
}

pub(crate) type SolvedCallMap = BTreeMap<Span, SolvedExprHint>;

type ClosureBodyWork<'a> = (Vec<(String, InferTyId)>, InferTyId, &'a Expr);

struct CallTreeCollector<'a, 'b> {
    bc: &'a mut BodyChecker<'b>,
    cx: InferCx,
    expr_tys: Vec<(Span, InferTyId)>,
    closure_bodies: Vec<ClosureBodyWork<'a>>,
    node_budget: usize,
}

impl<'a, 'b> CallTreeCollector<'a, 'b> {
    fn new(bc: &'a mut BodyChecker<'b>) -> Self {
        Self {
            bc,
            cx: InferCx::new(),
            expr_tys: Vec::new(),
            closure_bodies: Vec::new(),
            node_budget: 256,
        }
    }

    fn record(&mut self, span: Span, ty: InferTyId) -> InferTyId {
        self.expr_tys.push((span, ty));
        ty
    }

    fn lower_expr(&mut self, expr: &'a Expr, local_env: &BTreeMap<String, InferTyId>) -> InferTyId {
        if self.node_budget == 0 {
            return self.cx.fresh_ty_var();
        }
        self.node_budget -= 1;

        match &expr.kind {
            ExprKind::IntLit {
                suffix: Some(s), ..
            } => {
                let t = self.bc.sema.int_suffix_to_type(*s);
                let id = self.cx.concrete(t);
                self.record(expr.span, id)
            }
            ExprKind::IntLit { suffix: None, .. } => {
                let id = self.cx.fresh_int_var();
                self.record(expr.span, id)
            }
            ExprKind::FloatLit(__fl)
                if let FloatLitExpr {
                    suffix: Some(s), ..
                } = __fl.as_ref() =>
            {
                let t = match s {
                    FloatSuffix::F32 => TY_F32,
                    FloatSuffix::F64 => TY_F64,
                };
                let id = self.cx.concrete(t);
                self.record(expr.span, id)
            }
            ExprKind::FloatLit(__fl) if let FloatLitExpr { suffix: None, .. } = __fl.as_ref() => {
                let id = self.cx.fresh_float_var();
                self.record(expr.span, id)
            }
            ExprKind::BoolLit(_) => {
                let id = self.cx.concrete(TY_BOOL);
                self.record(expr.span, id)
            }
            ExprKind::CharLit(_) => {
                let id = self.cx.concrete(TY_CHAR);
                self.record(expr.span, id)
            }
            ExprKind::ByteLit(_) => {
                let id = self.cx.concrete(TY_U8);
                self.record(expr.span, id)
            }
            ExprKind::StrLit(_) => {
                let id = self.cx.concrete(TY_STR_REF);
                self.record(expr.span, id)
            }
            ExprKind::ByteStrLit(bytes) => {
                let arr = self.bc.sema.types.intern_array(TY_U8, bytes.len() as u64);
                let r = self.bc.sema.types.intern_ref(false, arr);
                let id = self.cx.concrete(r);
                self.record(expr.span, id)
            }
            ExprKind::Tuple(es) => {
                let elem_tys: Vec<InferTyId> =
                    es.iter().map(|e| self.lower_expr(e, local_env)).collect();
                let id = if elem_tys.is_empty() {
                    self.cx.concrete(TY_UNIT)
                } else {
                    self.cx.alloc(InferTy::Tuple(elem_tys))
                };
                self.record(expr.span, id)
            }
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr: inner,
            } => {
                let it = self.lower_expr(inner, local_env);
                let id = self.cx.alloc(InferTy::Ref {
                    mutable: matches!(op, UnaryOp::AddrOfMut),
                    inner: it,
                });
                self.record(expr.span, id)
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let it = self.lower_expr(inner, local_env);
                let out = self.cx.fresh_ty_var();
                let resolved = self.cx.resolve_shallow(it);
                match self.cx.node(resolved).clone() {
                    InferTy::Ref { inner: ri, .. } | InferTy::Ptr { inner: ri, .. } => {
                        let _ = self.cx.unify(self.bc.sema, out, ri);
                    }
                    InferTy::Concrete(ct) => {
                        if let Some(ri) = self.bc.sema.types.deref_inner(ct) {
                            let rid = self.cx.concrete(ri);
                            let _ = self.cx.unify(self.bc.sema, out, rid);
                        }
                    }
                    _ => {}
                }
                self.record(expr.span, out)
            }
            ExprKind::Block { block, .. } => {
                if let Some(tail) = block.tail.as_deref() {
                    let id = self.lower_expr(tail, local_env);
                    self.record(expr.span, id)
                } else {
                    let id = self.cx.concrete(TY_UNIT);
                    self.record(expr.span, id)
                }
            }
            ExprKind::Path { segs, args: __pa } => {
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() {
                    let vname = &segs[0];
                    if let Some(&lt) = local_env.get(vname) {
                        return self.record(expr.span, lt);
                    }
                    if let Some((_, lty)) = self.bc.lookup_local(vname) {
                        let id = self.lower_local_var(vname, lty);
                        return self.record(expr.span, id);
                    }
                    if let Some(Some(hty)) = self.bc.hint_env.get(vname) {
                        let id = self.cx.concrete(hty);
                        return self.record(expr.span, id);
                    }
                }
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(fid) =
                        self.bc
                            .sema
                            .resolve_fn_path(segs, self.bc.mod_id, self.bc.self_ty)
                {
                    let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
                    let ps: Vec<InferTyId> =
                        sig.params.iter().map(|&p| self.cx.concrete(p)).collect();
                    let r = self.cx.concrete(sig.ret);
                    let id = self.cx.alloc(InferTy::FnSig {
                        params: ps,
                        ret: r,
                        is_fn_ptr: false,
                    });
                    return self.record(expr.span, id);
                }
                if let Some(ct) = self.bc.quick_infer_expr_ty(expr) {
                    let id = self.cx.concrete(ct);
                    return self.record(expr.span, id);
                }
                let id = self.cx.fresh_ty_var();
                self.record(expr.span, id)
            }
            ExprKind::Closure {
                params, ret, body, ..
            } => {
                let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                let mut param_tys = Vec::with_capacity(params.len());
                let mut bindings = Vec::new();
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
                    self.bind_pat(&cp.pat, pt, &mut bindings);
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
                self.closure_bodies.push((bindings, ret_ty, body.as_ref()));
                let id = self.cx.alloc(InferTy::FnSig {
                    params: param_tys,
                    ret: ret_ty,
                    is_fn_ptr: false,
                });
                self.record(expr.span, id)
            }
            ExprKind::Call { callee, args } => self.lower_call(expr, callee, args, local_env),
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref();
                let recv_ty = self.lower_expr(receiver, local_env);
                if method == "clone" && args.is_empty() {
                    return self.record(expr.span, recv_ty);
                }
                if let Some(ct) = self.bc.quick_infer_expr_ty(expr) {
                    let id = self.cx.concrete(ct);
                    return self.record(expr.span, id);
                }
                let id = self.cx.fresh_ty_var();
                self.record(expr.span, id)
            }
            _ => {
                if let Some(ct) = self.bc.quick_infer_expr_ty(expr) {
                    let id = self.cx.concrete(ct);
                    return self.record(expr.span, id);
                }
                let id = self.cx.fresh_ty_var();
                self.record(expr.span, id)
            }
        }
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
            });
        }
        self.cx.concrete(lty)
    }

    fn bind_pat(&mut self, pat: &Pat, ty: InferTyId, out: &mut Vec<(String, InferTyId)>) {
        match &pat.kind {
            PatKind::Ident { name, subpat, .. } => {
                out.push((name.clone(), ty));
                if let Some(sp) = subpat {
                    self.bind_pat(sp, ty, out);
                }
            }
            PatKind::Tuple {
                elems,
                rest_pos: None,
            } => {
                let elem_vars: Vec<InferTyId> =
                    (0..elems.len()).map(|_| self.cx.fresh_ty_var()).collect();
                let tup = self.cx.alloc(InferTy::Tuple(elem_vars.clone()));
                let _ = self.cx.unify(self.bc.sema, ty, tup);
                for (p, et) in elems.iter().zip(elem_vars) {
                    self.bind_pat(p, et, out);
                }
            }
            PatKind::Ref { mutable, inner } => {
                let inner_v = self.cx.fresh_ty_var();
                let ref_ty = self.cx.alloc(InferTy::Ref {
                    mutable: *mutable,
                    inner: inner_v,
                });
                let _ = self.cx.unify(self.bc.sema, ty, ref_ty);
                self.bind_pat(inner, inner_v, out);
            }
            _ => {}
        }
    }

    fn lower_call(
        &mut self,
        expr: &'a Expr,
        callee: &'a Expr,
        args: &'a [Expr],
        local_env: &BTreeMap<String, InferTyId>,
    ) -> InferTyId {
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
        {
            let ty_args = __pa.ty_args();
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
                                let TypeGenericParam { name, .. } = __tp.as_ref();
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
                                subst.types.insert(name.clone(), v);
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
                    let lowered_params: Vec<InferTyId> = param_tes
                        .iter()
                        .map(|pte| {
                            self.cx
                                .lower_type_expr(self.bc.sema, pte, tpl.mod_id, None, &subst)
                        })
                        .collect();
                    let ret_ty = match tpl.decl.ret.as_ref() {
                        Some(rte) => {
                            self.cx
                                .lower_type_expr(self.bc.sema, rte, tpl.mod_id, None, &subst)
                        }
                        None => self.cx.concrete(TY_UNIT),
                    };
                    self.cx.enqueue_generic_bounds(
                        self.bc.sema,
                        &tpl.decl.generics,
                        &tpl.decl.where_trait_bounds,
                        &tpl.decl.where_assoc_bounds,
                        tpl.mod_id,
                        None,
                        &subst,
                    );
                    for (arg_expr, p_ty) in args.iter().zip(lowered_params) {
                        let a_ty = self.lower_expr(arg_expr, local_env);
                        let _ = self.cx.unify(self.bc.sema, p_ty, a_ty);
                    }
                    return self.record(expr.span, ret_ty);
                }
            }
            if ty_args.is_empty()
                && let Some(fid) =
                    self.bc
                        .sema
                        .resolve_fn_path(segs, self.bc.mod_id, self.bc.self_ty)
            {
                let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
                if sig.params.len() == args.len() {
                    for (arg_expr, &pt) in args.iter().zip(sig.params.iter()) {
                        let a_ty = self.lower_expr(arg_expr, local_env);
                        let pt_id = self.cx.concrete(pt);
                        let _ = self.cx.unify(self.bc.sema, pt_id, a_ty);
                    }
                    let ret_id = self.cx.concrete(sig.ret);
                    return self.record(expr.span, ret_id);
                }
            }
        }
        if let Some(ct) = self.bc.quick_infer_expr_ty(expr) {
            let id = self.cx.concrete(ct);
            return self.record(expr.span, id);
        }
        let id = self.cx.fresh_ty_var();
        self.record(expr.span, id)
    }

    fn refine_closure_bodies(&mut self) {
        let bodies = core::mem::take(&mut self.closure_bodies);
        for (bindings, ret_ty, body_expr) in bodies {
            let env: BTreeMap<String, InferTyId> = bindings.into_iter().collect();
            if let ExprKind::Path { segs, args: __pa } = &body_expr.kind
                && segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(&bt) = env.get(&segs[0])
            {
                let _ = self.cx.unify(self.bc.sema, ret_ty, bt);
            } else if let Some(ct) = self.bc.quick_infer_expr_ty(body_expr) {
                let cid = self.cx.concrete(ct);
                let _ = self.cx.unify(self.bc.sema, ret_ty, cid);
            }
        }
    }
}

pub(in crate::rust::sema) fn solve_generic_call_tree(
    bc: &mut BodyChecker<'_>,
    root_expr: &Expr,
    expected_ty: Option<TypeId>,
    expected_closure_sig: Option<&(Vec<TypeId>, Option<TypeId>)>,
) -> SolvedCallMap {
    let mut col = CallTreeCollector::new(bc);
    let root_ty = col.lower_expr(root_expr, &BTreeMap::new());
    if let Some(et) = expected_ty {
        let et_id = col.cx.concrete(et);
        let _ = col.cx.unify(col.bc.sema, root_ty, et_id);
    }
    if let Some((ps, ret_opt)) = expected_closure_sig {
        let ips: Vec<InferTyId> = ps.iter().map(|&p| col.cx.concrete(p)).collect();
        let ir = match ret_opt {
            Some(r) => col.cx.concrete(*r),
            None => col.cx.fresh_ty_var(),
        };
        let sig_id = col.cx.alloc(InferTy::FnSig {
            params: ips,
            ret: ir,
            is_fn_ptr: false,
        });
        let _ = col.cx.unify(col.bc.sema, root_ty, sig_id);
    }
    col.cx.solve_obligations(col.bc.sema);
    col.refine_closure_bodies();
    col.cx.solve_obligations(col.bc.sema);

    let mut out = SolvedCallMap::new();
    let recorded = core::mem::take(&mut col.expr_tys);
    for (sp, ty_id) in recorded {
        let exp_ty = col.cx.materialize(col.bc.sema, ty_id, sp);
        let exp_csig = col.cx.materialize_fn_sig(col.bc.sema, ty_id, sp);
        if exp_ty.is_some() || exp_csig.is_some() {
            out.entry(sp)
                .and_modify(|h| {
                    if h.expected_ty.is_none() {
                        h.expected_ty = exp_ty;
                    }
                    if h.expected_closure_sig.is_none() {
                        h.expected_closure_sig = exp_csig.clone();
                    }
                })
                .or_insert(SolvedExprHint {
                    expected_ty: exp_ty,
                    expected_closure_sig: exp_csig,
                });
        }
    }
    out
}

/// Infers an incomplete `let` binding type (such as `vec![0]`, `Vec::new()`,
/// `MyMap::new()`, `vec![Point2D::new(x, y)]`, `None`, `[0; N]`) from downstream
/// statements using real function/method/trait signatures and alias expansion.
pub(in crate::rust::sema) fn solve_local_binding_ty(
    bc: &mut BodyChecker<'_>,
    name: &str,
    init: &Expr,
    rem: &[Stmt],
    tail: Option<&Expr>,
    block_expected: Option<TypeId>,
) -> Option<TypeId> {
    let mut solver = LocalConstraintSolver::new(bc);
    let var_ty = solver.lower_incomplete_init(init)?;
    let mut env: BTreeMap<String, InferTyId> = BTreeMap::new();
    env.insert(String::from(name), var_ty);
    solver.collect_stmt_constraints(rem, tail, block_expected, &mut env, 0);
    solver.solve_worklist();
    solver.cx.materialize(solver.bc.sema, var_ty, init.span)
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
    solver.collect_stmt_constraints(rem, tail, block_expected, &mut env, 0);
    solver.solve_worklist();
    solver.cx.materialize(solver.bc.sema, ret_ty, init.span)
}

/// Infers a concrete expected receiver type for `receiver.method(args)` when
/// the outer expression carries an `expected` type (e.g.
/// `try_fold_peek(iter, 0, f).err()` with expected `Option<usize>`, or any
/// generic wrapper/combinator call whose method return constrains the
/// receiver's type parameters).
pub(in crate::rust::sema) fn solve_method_recv_expected(
    bc: &mut BodyChecker<'_>,
    receiver: &Expr,
    method: &str,
    ty_args: &[GenericArg],
    args: &[Expr],
    expected: TypeId,
    span: Span,
) -> Option<TypeId> {
    let mut solver = LocalConstraintSolver::new(bc);
    let env = BTreeMap::new();
    let recv_ty = solver.lower_value_expr(receiver, &env);
    if !solver.cx.has_unresolved_var(recv_ty) {
        return None;
    }
    let ret_ty = solver.unify_method_call(recv_ty, method, ty_args, args, &env, span)?;
    let exp_id = solver.cx.concrete(expected);
    if solver.cx.unify(solver.bc.sema, ret_ty, exp_id).is_err() {
        return None;
    }
    solver.solve_worklist();
    solver
        .cx
        .materialize(solver.bc.sema, recv_ty, receiver.span)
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

struct LocalConstraintSolver<'a, 'b> {
    bc: &'a mut BodyChecker<'b>,
    cx: InferCx,
    deferred_closures: Vec<(BTreeMap<String, InferTyId>, InferTyId, &'a Expr)>,
    visited_closures: BTreeSet<Span>,
    budget: usize,
}

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    fn new(bc: &'a mut BodyChecker<'b>) -> Self {
        Self {
            bc,
            cx: InferCx::new(),
            deferred_closures: Vec::new(),
            visited_closures: BTreeSet::new(),
            budget: 512,
        }
    }

    fn solve_worklist(&mut self) {
        self.cx.solve_obligations(self.bc.sema);
        for _ in 0..8 {
            if self.deferred_closures.is_empty() || self.budget == 0 {
                break;
            }
            let wave = core::mem::take(&mut self.deferred_closures);
            for (mut cenv, ret_ty, body) in wave {
                if self.budget == 0 {
                    break;
                }
                if let ExprKind::Block { block, .. } = &body.kind {
                    self.collect_stmt_constraints(
                        &block.stmts,
                        block.tail.as_deref(),
                        None,
                        &mut cenv,
                        0,
                    );
                    let bty = match block.tail.as_deref() {
                        Some(t) => self.lower_value_expr(t, &cenv),
                        None => self.cx.concrete(TY_UNIT),
                    };
                    let _ = self.cx.unify(self.bc.sema, ret_ty, bty);
                } else {
                    self.collect_expr_constraints(body, &mut cenv, 0);
                    let bty = self.lower_value_expr(body, &cenv);
                    let _ = self.cx.unify(self.bc.sema, ret_ty, bty);
                }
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
        match &pat.kind {
            PatKind::Ident { name, subpat, .. } => {
                env.insert(name.clone(), ty);
                if let Some(sp) = subpat {
                    self.bind_pat_into_env(sp, ty, env);
                }
            }
            PatKind::Tuple {
                elems,
                rest_pos: None,
            } => {
                let elem_vars: Vec<InferTyId> =
                    (0..elems.len()).map(|_| self.cx.fresh_ty_var()).collect();
                let tup = self.cx.alloc(InferTy::Tuple(elem_vars.clone()));
                let _ = self.cx.unify(self.bc.sema, ty, tup);
                for (p, et) in elems.iter().zip(elem_vars) {
                    self.bind_pat_into_env(p, et, env);
                }
            }
            PatKind::Ref { mutable, inner } => {
                let inner_v = self.cx.fresh_ty_var();
                let ref_ty = self.cx.alloc(InferTy::Ref {
                    mutable: *mutable,
                    inner: inner_v,
                });
                let _ = self.cx.unify(self.bc.sema, ty, ref_ty);
                self.bind_pat_into_env(inner, inner_v, env);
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
        if let ExprKind::Call { callee, args } = &init.kind
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(raw_gid) = self
                .bc
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.bc.mod_id)
        {
            return self.lower_generic_assoc_ctor(
                raw_gid,
                segs.last().unwrap(),
                args,
                &BTreeMap::new(),
            );
        }
        None
    }

    fn lower_incomplete_call_ret(&mut self, init: &'a Expr) -> Option<InferTyId> {
        if let ExprKind::Try(inner) = &init.kind {
            let inner_ty = self.lower_incomplete_call_ret(inner)?;
            return self.unwrap_try_ok_infer_ty(inner_ty);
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
                            let TypeGenericParam { name, .. } = __tp.as_ref();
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
                            subst.types.insert(name.clone(), v);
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
            return self.lower_generic_assoc_ctor(raw_gid, segs.last().unwrap(), args, env);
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

    fn lower_generic_assoc_ctor(
        &mut self,
        raw_gid: GenericTypeId,
        method: &str,
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
    ) -> Option<InferTyId> {
        let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
        let (_, imp, fdecl, _) = self
            .bc
            .sema
            .find_generic_impl_for_type_template(gid, method)?;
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
        for gp in imp.block.generics.iter().chain(fdecl.generics.iter()) {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    subst.types.insert(name.clone(), self.cx.fresh_ty_var());
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    subst.consts.insert(name.clone(), self.cx.fresh_const_var());
                }
            }
        }
        let self_infer =
            self.cx
                .lower_type_expr(self.bc.sema, &imp.block.target, imp.mod_id, None, &subst);
        self.cx.enqueue_generic_bounds(
            self.bc.sema,
            &imp.block.generics,
            &imp.block.where_trait_bounds,
            &imp.block.where_assoc_bounds,
            imp.mod_id,
            Some(self_infer),
            &subst,
        );
        self.cx.enqueue_generic_bounds(
            self.bc.sema,
            &fdecl.generics,
            &fdecl.where_trait_bounds,
            &fdecl.where_assoc_bounds,
            imp.mod_id,
            Some(self_infer),
            &subst,
        );
        for (arg_e, pte) in args.iter().zip(param_tes.iter()) {
            let pt =
                self.cx
                    .lower_type_expr(self.bc.sema, pte, imp.mod_id, Some(self_infer), &subst);
            let at = self.lower_value_expr(arg_e, env);
            self.unify_arg_with_param(at, pt);
        }
        let ret_ty = match fdecl.ret.as_ref() {
            Some(rte) => {
                self.cx
                    .lower_type_expr(self.bc.sema, rte, imp.mod_id, Some(self_infer), &subst)
            }
            None => self_infer,
        };
        Some(ret_ty)
    }

    fn lower_value_expr(&mut self, expr: &'a Expr, env: &BTreeMap<String, InferTyId>) -> InferTyId {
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
            ExprKind::Path { segs, args: __pa }
                if segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty() =>
            {
                if let Some(&t) = env.get(&segs[0]) {
                    return t;
                }
                if let Some((_, t)) = self.bc.lookup_local(&segs[0]) {
                    return self.cx.concrete(t);
                }
                if let Some(Some(t)) = self.bc.hint_env.get(&segs[0]) {
                    return self.cx.concrete(t);
                }
                if let Some(t) = self.bc.quick_infer_expr_ty(expr) {
                    return self.cx.concrete(t);
                }
                self.cx.fresh_ty_var()
            }
            ExprKind::Field { base, field } => {
                if let Some(t) = self.bc.quick_infer_expr_ty(expr) {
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
                        .bc
                        .sema
                        .types
                        .deref_inner(ct)
                        .map(|ri| self.cx.concrete(ri))
                        .unwrap_or_else(|| self.cx.fresh_ty_var()),
                    _ => self.cx.fresh_ty_var(),
                }
            }
            ExprKind::Try(inner) => {
                let it = self.lower_value_expr(inner, env);
                self.unwrap_try_ok_infer_ty(it)
                    .unwrap_or_else(|| self.cx.fresh_ty_var())
            }
            ExprKind::Block { block, .. } => match block.tail.as_deref() {
                Some(t) => self.lower_value_expr(t, env),
                None if block.stmts.is_empty() => self.cx.concrete(TY_UNIT),
                None => self.cx.fresh_ty_var(),
            },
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
                } else if let Some(t) = ae.body.tail.as_deref() {
                    self.lower_value_expr(t, env)
                } else if ae.body.stmts.is_empty() {
                    self.cx.concrete(TY_UNIT)
                } else {
                    // Statements without a tail expression may return a value via `return expr;`.
                    self.cx.fresh_ty_var()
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
                let mut cenv = env.clone();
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
                    self.bind_pat_into_env(&cp.pat, pt, &mut cenv);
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
                if self.visited_closures.insert(expr.span) {
                    self.deferred_closures.push((cenv, ret_ty, body.as_ref()));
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
            ExprKind::Call { .. } => {
                if let Some(t) = self.lower_call_in_env(expr, env) {
                    return t;
                }
                if let Some(t) = self.bc.quick_infer_expr_ty(expr) {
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
                if let Some(ret) =
                    self.unify_method_call(rty, method, ty_args, args, env, expr.span)
                {
                    return ret;
                }
                if let Some(t) = self.bc.quick_infer_expr_ty(expr) {
                    return self.cx.concrete(t);
                }
                self.cx.fresh_ty_var()
            }
            ExprKind::Binary { lhs, rhs, op } => {
                let lt = self.lower_value_expr(lhs, env);
                let rt = self.lower_value_expr(rhs, env);
                match op {
                    BinOpKind::Add
                    | BinOpKind::Sub
                    | BinOpKind::Mul
                    | BinOpKind::Div
                    | BinOpKind::Rem
                    | BinOpKind::BitAnd
                    | BinOpKind::BitOr
                    | BinOpKind::BitXor => {
                        let _ = self.cx.unify(self.bc.sema, lt, rt);
                        lt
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
                    BinOpKind::Shl | BinOpKind::Shr => lt,
                }
            }
            _ => {
                if let Some(t) = self.bc.quick_infer_expr_ty(expr) {
                    self.cx.concrete(t)
                } else {
                    self.cx.fresh_ty_var()
                }
            }
        }
    }

    fn step_concrete_deref(&mut self, ct: TypeId) -> Option<InferTyId> {
        if let Some(inner) = self.bc.sema.types.deref_inner(ct) {
            return Some(self.cx.concrete(inner));
        }
        if let Some(inner) = self.bc.sema.box_inner_ty(ct) {
            return Some(self.cx.concrete(inner));
        }
        if let Some(inner) = self.bc.sema.rc_inner_ty(ct) {
            return Some(self.cx.concrete(inner));
        }
        if let Some(elem) = self.bc.sema.vec_elem_ty(ct) {
            let sl = self.bc.sema.types.intern_slice(elem);
            return Some(self.cx.concrete(sl));
        }
        if self.bc.sema.is_string_ty(ct) {
            return Some(self.cx.concrete(TY_STR));
        }
        let dtid = self.bc.sema.core_trait_id("ops", "Deref")?;
        let target = self.bc.sema.resolve_assoc_type(ct, Some(dtid), "Target")?;
        (target != ct).then(|| self.cx.concrete(target))
    }

    fn step_infer_deref(&mut self, cur: InferTyId) -> Option<InferTyId> {
        let dtid = self.bc.sema.core_trait_id("ops", "Deref")?;
        let target = self.cx.fresh_ty_var();
        self.cx.obligations.push(Obligation::Projection {
            target,
            self_ty: cur,
            trait_id: Some(dtid),
            trait_args: Vec::new(),
            assoc: String::from("Target"),
        });
        self.cx.solve_obligations(self.bc.sema);
        let res = self.cx.resolve_shallow(target);
        (res != target).then_some(res)
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_method_decl(
        &mut self,
        self_infer: InferTyId,
        subst_env: &SubstEnv,
        fdecl: &FnDecl,
        fn_mod: usize,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
    ) -> Option<InferTyId> {
        if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })) {
            return None;
        }
        let typed_params: Vec<&TypeExpr> = fdecl
            .params
            .iter()
            .skip(1)
            .filter_map(|p| match p {
                FnParam::Typed { ty, .. } => Some(ty),
                FnParam::SelfParam { .. } => None,
            })
            .collect();
        if typed_params.len() != args.len() {
            return None;
        }
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        let mut subst = InferSubst::default();
        for (k, &v) in &subst_env.types {
            subst.types.insert(k.clone(), self.cx.concrete(v));
        }
        for (k, &(v, _)) in &subst_env.consts {
            subst.consts.insert(k.clone(), InferConst::Concrete(v));
        }
        for (idx, gp) in fdecl.generics.iter().enumerate() {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    let v = if let Some(GenericArg::Type(ate)) = method_ty_args.get(idx) {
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
                    subst.types.insert(name.clone(), v);
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    let c = if let Some(GenericArg::Const(ace)) = method_ty_args.get(idx) {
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
            &fdecl.generics,
            &fdecl.where_trait_bounds,
            &fdecl.where_assoc_bounds,
            fn_mod,
            Some(self_infer),
            &subst,
        );
        for (arg_e, pte) in args.iter().zip(typed_params.iter()) {
            let pt = self
                .cx
                .lower_type_expr(self.bc.sema, pte, fn_mod, Some(self_infer), &subst);
            let at = self.lower_value_expr(arg_e, env);
            self.unify_arg_with_param(at, pt);
        }
        let ret = match fdecl.ret.as_ref() {
            Some(rte) => {
                self.cx
                    .lower_type_expr(self.bc.sema, rte, fn_mod, Some(self_infer), &subst)
            }
            None => self.cx.concrete(TY_UNIT),
        };
        Some(ret)
    }

    fn unify_method_call(
        &mut self,
        recv_ty: InferTyId,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        span: Span,
    ) -> Option<InferTyId> {
        let mut deref_chain: Vec<InferTyId> = Vec::new();
        let mut cur = self.cx.resolve_shallow(recv_ty);
        for _ in 0..6 {
            deref_chain.push(cur);
            let next = match self.cx.node(cur).clone() {
                InferTy::Ref { inner, .. } | InferTy::Ptr { inner, .. } => {
                    Some(self.cx.resolve_shallow(inner))
                }
                InferTy::Concrete(ct) => self.step_concrete_deref(ct),
                InferTy::Adt {
                    gid,
                    args: adt_args,
                } => {
                    let canon = self.bc.sema.unwrap_generic_type_alias(gid);
                    if Some(canon) == self.bc.sema.core_vec_gid()
                        && let Some(InferArg::Type(el)) = adt_args.first().copied()
                    {
                        Some(self.cx.alloc(InferTy::Slice(el)))
                    } else if Some(canon) == self.bc.sema.core_box_gid()
                        && let Some(InferArg::Type(el)) = adt_args.first().copied()
                    {
                        Some(self.cx.resolve_shallow(el))
                    } else if let Some(ct) = self.cx.materialize(self.bc.sema, cur, span) {
                        self.step_concrete_deref(ct)
                    } else {
                        self.step_infer_deref(cur)
                    }
                }
                _ => None,
            };
            let Some(n) = next else {
                break;
            };
            if deref_chain.contains(&n) {
                break;
            }
            cur = n;
        }

        // Pass 1: Inherent methods along the auto-deref chain (Rust prefers inherent over trait).
        for &cand in &deref_chain {
            let cand = self.cx.resolve_shallow(cand);
            match self.cx.node(cand).clone() {
                InferTy::Concrete(ct) => {
                    if let Some(fid) = self.bc.sema.get_inherent_method(ct, method) {
                        let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
                        if sig.params.len() == args.len() + 1 {
                            for (arg_e, &pt) in args.iter().zip(sig.params.iter().skip(1)) {
                                let at = self.lower_value_expr(arg_e, env);
                                let pt_id = self.cx.concrete(pt);
                                self.unify_arg_with_param(at, pt_id);
                            }
                            return Some(self.cx.concrete(sig.ret));
                        }
                    }
                    if let Some((_, subst_env, fdecl, _, fn_mod, _)) =
                        self.bc.sema.find_generic_impl_method(ct, method)
                        && let Some(ret) = self.apply_method_decl(
                            cand,
                            &subst_env,
                            &fdecl,
                            fn_mod,
                            method_ty_args,
                            args,
                            env,
                        )
                    {
                        return Some(ret);
                    }
                }
                InferTy::Adt { gid, .. } => {
                    if let Some(ct) = self.cx.materialize(self.bc.sema, cand, span) {
                        if let Some(fid) = self.bc.sema.get_inherent_method(ct, method) {
                            let sig = self.bc.sema.fn_sigs[fid.0 as usize].clone();
                            if sig.params.len() == args.len() + 1 {
                                for (arg_e, &pt) in args.iter().zip(sig.params.iter().skip(1)) {
                                    let at = self.lower_value_expr(arg_e, env);
                                    let pt_id = self.cx.concrete(pt);
                                    self.unify_arg_with_param(at, pt_id);
                                }
                                return Some(self.cx.concrete(sig.ret));
                            }
                        }
                        if let Some((_, subst_env, fdecl, _, fn_mod, _)) =
                            self.bc.sema.find_generic_impl_method(ct, method)
                            && let Some(ret) = self.apply_method_decl(
                                cand,
                                &subst_env,
                                &fdecl,
                                fn_mod,
                                method_ty_args,
                                args,
                                env,
                            )
                        {
                            return Some(ret);
                        }
                    }
                    let canon_gid = self.bc.sema.unwrap_generic_type_alias(gid);
                    if let Some((_, imp, fdecl, _)) = self
                        .bc
                        .sema
                        .find_generic_impl_for_type_template(canon_gid, method)
                        && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .skip(1)
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                FnParam::SelfParam { .. } => None,
                            })
                            .collect();
                        if typed_params.len() == args.len() {
                            let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                            let mut subst = InferSubst::default();
                            for gp in &imp.block.generics {
                                match gp {
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name, .. } = __tp.as_ref();
                                        subst.types.insert(name.clone(), self.cx.fresh_ty_var());
                                    }
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name, .. } = __cp.as_ref();
                                        subst
                                            .consts
                                            .insert(name.clone(), self.cx.fresh_const_var());
                                    }
                                }
                            }
                            for (idx, gp) in fdecl.generics.iter().enumerate() {
                                match gp {
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name, .. } = __tp.as_ref();
                                        let v = if let Some(GenericArg::Type(ate)) =
                                            method_ty_args.get(idx)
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
                                        subst.types.insert(name.clone(), v);
                                    }
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name, .. } = __cp.as_ref();
                                        let c = if let Some(GenericArg::Const(ace)) =
                                            method_ty_args.get(idx)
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
                                        subst.consts.insert(name.clone(), c);
                                    }
                                }
                            }
                            let imp_self = self.cx.lower_type_expr(
                                self.bc.sema,
                                &imp.block.target,
                                imp.mod_id,
                                None,
                                &subst,
                            );
                            if self.cx.unify(self.bc.sema, imp_self, cand).is_ok() {
                                self.cx.enqueue_generic_bounds(
                                    self.bc.sema,
                                    &imp.block.generics,
                                    &imp.block.where_trait_bounds,
                                    &imp.block.where_assoc_bounds,
                                    imp.mod_id,
                                    Some(imp_self),
                                    &subst,
                                );
                                self.cx.enqueue_generic_bounds(
                                    self.bc.sema,
                                    &fdecl.generics,
                                    &fdecl.where_trait_bounds,
                                    &fdecl.where_assoc_bounds,
                                    imp.mod_id,
                                    Some(imp_self),
                                    &subst,
                                );
                                for (arg_e, pte) in args.iter().zip(typed_params.iter()) {
                                    let pt = self.cx.lower_type_expr(
                                        self.bc.sema,
                                        pte,
                                        imp.mod_id,
                                        Some(imp_self),
                                        &subst,
                                    );
                                    let at = self.lower_value_expr(arg_e, env);
                                    self.unify_arg_with_param(at, pt);
                                }
                                let ret = match fdecl.ret.as_ref() {
                                    Some(rte) => self.cx.lower_type_expr(
                                        self.bc.sema,
                                        rte,
                                        imp.mod_id,
                                        Some(imp_self),
                                        &subst,
                                    ),
                                    None => self.cx.concrete(TY_UNIT),
                                };
                                return Some(ret);
                            }
                        }
                    }
                }
                InferTy::Slice(elem_ty) => {
                    if args.is_empty()
                        && matches!(method, "first" | "last" | "first_mut" | "last_mut")
                        && let Some(ogid) = self.bc.sema.core_option_gid()
                    {
                        let rty = self.cx.alloc(InferTy::Ref {
                            mutable: method.ends_with("_mut"),
                            inner: elem_ty,
                        });
                        return Some(self.cx.alloc(InferTy::Adt {
                            gid: ogid,
                            args: vec![InferArg::Type(rty)],
                        }));
                    }
                }
                _ => {}
            }
        }

        // Pass 2: Trait methods along the auto-deref chain when no inherent method matched.
        for &cand in &deref_chain {
            let cand = self.cx.resolve_shallow(cand);
            let ct = match self.cx.node(cand) {
                InferTy::Concrete(ct) => Some(*ct),
                _ => self.cx.materialize(self.bc.sema, cand, span),
            };
            let Some(ct) = ct else {
                continue;
            };
            if let Some((_, subst_env, fdecl, _, fn_mod, _)) =
                self.bc.sema.find_trait_impl_method(ct, method, None)
                && let Some(ret) = self.apply_method_decl(
                    cand,
                    &subst_env,
                    &fdecl,
                    fn_mod,
                    method_ty_args,
                    args,
                    env,
                )
            {
                return Some(ret);
            }
        }
        None
    }

    fn unify_arg_with_param(&mut self, arg_ty: InferTyId, param_ty: InferTyId) {
        let a = self.cx.resolve_shallow(arg_ty);
        let p = self.cx.resolve_shallow(param_ty);
        // Unsizing coercion: `&[T; N]` / `&mut [T; N]` / `&Vec<T>` / `&mut Vec<T>` -> `&[T]` / `&mut [T]`.
        if let (
            InferTy::Ref {
                mutable: am,
                inner: ai,
            },
            InferTy::Ref {
                mutable: pm,
                inner: pi,
            },
        ) = (self.cx.node(a).clone(), self.cx.node(p).clone())
            && (am == pm || (am && !pm))
        {
            let ai_res = self.cx.resolve_shallow(ai);
            let pi_res = self.cx.resolve_shallow(pi);
            if let (InferTy::Array { elem: ae, .. }, InferTy::Slice(pe)) =
                (self.cx.node(ai_res).clone(), self.cx.node(pi_res).clone())
            {
                let _ = self.cx.unify(self.bc.sema, ae, pe);
                return;
            }
            if let (InferTy::Adt { gid, args }, InferTy::Slice(pe)) =
                (self.cx.node(ai_res).clone(), self.cx.node(pi_res).clone())
                && Some(self.bc.sema.unwrap_generic_type_alias(gid)) == self.bc.sema.core_vec_gid()
                && let Some(InferArg::Type(ae)) = args.first().copied()
            {
                let _ = self.cx.unify(self.bc.sema, ae, pe);
                return;
            }
        }
        let _ = self.cx.unify(self.bc.sema, a, p);
    }

    fn collect_expr_constraints(
        &mut self,
        expr: &'a Expr,
        env: &mut BTreeMap<String, InferTyId>,
        depth: u32,
    ) {
        if depth > 12 || self.budget == 0 {
            return;
        }
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && let Some(gfid) = self.bc.sema.resolve_generic_fn_path(segs, self.bc.mod_id)
                {
                    let ty_args = __pa.ty_args();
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
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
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
                                    subst.types.insert(name.clone(), v);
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
                            let p_ty = self.cx.lower_type_expr(
                                self.bc.sema,
                                pte,
                                tpl.mod_id,
                                None,
                                &subst,
                            );
                            let a_ty = self.lower_value_expr(arg_e, env);
                            self.unify_arg_with_param(a_ty, p_ty);
                        }
                    }
                }
                for a in args {
                    self.collect_expr_constraints(a, env, depth + 1);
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
                let _ = self.unify_method_call(rty, method, ty_args, args, env, expr.span);
                self.collect_expr_constraints(receiver, env, depth + 1);
                for a in args {
                    self.collect_expr_constraints(a, env, depth + 1);
                }
            }
            ExprKind::Index { base, index } => {
                let idx_ty = self.lower_value_expr(index, env);
                if let Some(bty) = self.bc.quick_infer_expr_ty(base) {
                    let b_inner = self.bc.sema.types.deref_inner(bty).unwrap_or(bty);
                    if matches!(
                        self.bc.sema.types.get(b_inner),
                        TypeKind::Slice(_) | TypeKind::Array { .. }
                    ) || self.bc.sema.vec_elem_ty(b_inner).is_some()
                    {
                        let usize_id = self.cx.concrete(TY_USIZE);
                        let _ = self.cx.unify(self.bc.sema, idx_ty, usize_id);
                    } else if let Some(idx_tid) = self.bc.sema.core_trait_id("ops", "Index") {
                        let b_id = self.cx.concrete(b_inner);
                        self.cx.obligations.push(Obligation::Trait(TraitPredicate {
                            self_ty: b_id,
                            trait_id: idx_tid,
                            args: vec![InferArg::Type(idx_ty)],
                            assoc_eqs: Vec::new(),
                        }));
                    }
                }
                self.collect_expr_constraints(base, env, depth + 1);
                self.collect_expr_constraints(index, env, depth + 1);
            }
            ExprKind::Try(inner)
            | ExprKind::Unary { expr: inner, .. }
            | ExprKind::Cast { expr: inner, .. }
            | ExprKind::Field { base: inner, .. } => {
                self.collect_expr_constraints(inner, env, depth + 1);
            }
            ExprKind::Binary { lhs, rhs, .. } | ExprKind::Assign { lhs, rhs } => {
                let _ = self.lower_value_expr(expr, env);
                self.collect_expr_constraints(lhs, env, depth + 1);
                self.collect_expr_constraints(rhs, env, depth + 1);
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                let mut inner_env = env.clone();
                self.collect_stmt_constraints(
                    &block.stmts,
                    block.tail.as_deref(),
                    None,
                    &mut inner_env,
                    depth + 1,
                );
            }
            ExprKind::While(__wh) => {
                let WhileExpr { body: block, .. } = __wh.as_ref();
                let mut inner_env = env.clone();
                self.collect_stmt_constraints(
                    &block.stmts,
                    block.tail.as_deref(),
                    None,
                    &mut inner_env,
                    depth + 1,
                );
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr { body: block, .. } = __wl.as_ref();
                let mut inner_env = env.clone();
                self.collect_stmt_constraints(
                    &block.stmts,
                    block.tail.as_deref(),
                    None,
                    &mut inner_env,
                    depth + 1,
                );
            }
            ExprKind::For(__fe) => {
                let ForExpr { body: block, .. } = __fe.as_ref();
                let mut inner_env = env.clone();
                self.collect_stmt_constraints(
                    &block.stmts,
                    block.tail.as_deref(),
                    None,
                    &mut inner_env,
                    depth + 1,
                );
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.collect_expr_constraints(cond, env, depth + 1);
                let mut inner_env = env.clone();
                self.collect_stmt_constraints(
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    None,
                    &mut inner_env,
                    depth + 1,
                );
                if let Some(ee) = else_expr {
                    self.collect_expr_constraints(ee, env, depth + 1);
                }
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                self.collect_expr_constraints(scrutinee, env, depth + 1);
                let mut inner_env = env.clone();
                self.collect_stmt_constraints(
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    None,
                    &mut inner_env,
                    depth + 1,
                );
                if let Some(ee) = else_expr {
                    self.collect_expr_constraints(ee, env, depth + 1);
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.collect_expr_constraints(scrutinee, env, depth + 1);
                for arm in arms {
                    if let Some(g) = &arm.guard {
                        self.collect_expr_constraints(g, env, depth + 1);
                    }
                    self.collect_expr_constraints(&arm.body, env, depth + 1);
                }
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for el in es {
                    self.collect_expr_constraints(el, env, depth + 1);
                }
            }
            ExprKind::Return { value: Some(v) } | ExprKind::Break { value: Some(v), .. } => {
                self.collect_expr_constraints(v, env, depth + 1);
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
        depth: u32,
    ) {
        if depth > 12 || self.budget == 0 {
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
                    if let Some(ie) = init {
                        self.collect_expr_constraints(ie, env, depth + 1);
                        if let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        {
                            let val_ty = self.lower_value_expr(ie, env);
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
                                env.insert(bname.clone(), ann_ty);
                            } else {
                                env.insert(bname.clone(), val_ty);
                            }
                        }
                    }
                    if let Some(eb) = else_blk {
                        let mut eb_env = env.clone();
                        self.collect_stmt_constraints(
                            &eb.stmts,
                            eb.tail.as_deref(),
                            None,
                            &mut eb_env,
                            depth + 1,
                        );
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    self.collect_expr_constraints(expr, env, depth + 1);
                }
                StmtKind::Item(_) => {}
            }
        }
        if let Some(t) = tail {
            self.collect_expr_constraints(t, env, depth + 1);
            if let Some(exp) = block_expected
                && exp != TY_UNIT
            {
                let tail_ty = self.lower_value_expr(t, env);
                let exp_id = self.cx.concrete(exp);
                let _ = self.cx.unify(self.bc.sema, tail_ty, exp_id);
            }
        }
    }
}
