//! Checking of calls against the signature of a declaration.

use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::env::Env;
use super::solve_expr::LocalConstraintSolver;
use super::{InferArg, InferSubst, InferTyId};

/// The declaration a call resolves to, with its type parameters replaced by `subst`.
#[derive(Clone, Copy)]
pub(super) struct Callee<'s> {
    pub decl: &'s FnDecl,
    pub mod_id: usize,
    pub self_ty: Option<InferTyId>,
    pub subst: &'s InferSubst,
}

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    /// Adds to `subst` the explicit argument of each generic parameter, or a variable.
    pub(super) fn instantiate_generics(
        &mut self,
        generics: &[GenericParam],
        explicit: &[GenericArg],
        where_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        subst: &mut InferSubst,
    ) -> Vec<InferArg> {
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        let mod_id = self.bc.mod_id;
        let none = InferSubst::default();
        let mut args = Vec::with_capacity(generics.len());
        for (idx, gp) in generics.iter().enumerate() {
            match gp {
                GenericParam::Type(tp) => {
                    let v = match explicit.get(idx) {
                        Some(GenericArg::Type(te)) => {
                            self.cx
                                .lower_type_expr(self.bc.sema, te, mod_id, cur_self, &none)
                        }
                        _ => self.cx.fresh_ty_var_for_param(tp, where_bounds),
                    };
                    subst.types.insert(tp.name.clone(), v);
                    args.push(InferArg::Type(v));
                }
                GenericParam::Const(cp) => {
                    let c = match explicit.get(idx) {
                        Some(ga) => {
                            self.cx
                                .lower_generic_const_arg(self.bc.sema, ga, mod_id, &none)
                        }
                        None => self.cx.fresh_const_var(),
                    };
                    subst.consts.insert(cp.name.clone(), c);
                    args.push(InferArg::Const(c));
                }
            }
        }
        subst.declare(generics, where_bounds);
        args
    }

    /// Unifies `args` with the typed parameters of `callee` after the first `skip`, and
    /// returns the result type.
    pub(super) fn check_declared_call(
        &mut self,
        args: &'a [Expr],
        callee: Callee<'_>,
        skip: usize,
        env: &Env,
    ) -> InferTyId {
        let mut params = Vec::with_capacity(args.len());
        for te in callee.decl.typed_params().skip(skip) {
            params.push(self.lower_in_callee(te, callee));
        }
        let ret = match &callee.decl.ret {
            Some(te) => self.lower_in_callee(te, callee),
            None => self.cx.concrete(TY_UNIT),
        };
        self.unify_args(args, &params, env);
        ret
    }

    pub(super) fn lower_in_callee(&mut self, te: &TypeExpr, callee: Callee<'_>) -> InferTyId {
        self.cx.lower_type_expr(
            self.bc.sema,
            te,
            callee.mod_id,
            callee.self_ty,
            callee.subst,
        )
    }

    /// Unifies `args` with the parameters of a signature without generic parameters.
    pub(super) fn check_sig_call(
        &mut self,
        args: &'a [Expr],
        params: &[TypeId],
        ret: InferTyId,
        env: &Env,
    ) -> InferTyId {
        let params: Vec<InferTyId> = params.iter().map(|&p| self.cx.concrete(p)).collect();
        self.unify_args(args, &params, env);
        ret
    }

    fn unify_args(&mut self, args: &'a [Expr], params: &[InferTyId], env: &Env) {
        for (arg, &pt) in args.iter().zip(params) {
            let at = self.lower_value_expr(arg, env);
            self.unify_arg_with_param(at, pt);
        }
    }

    /// Checks arguments against parameter types for a call with the result `ret`. An argument
    /// is checked with the parameter type that the expected result implies, and closures come
    /// after the arguments that determine their signatures.
    pub(super) fn check_args(
        &mut self,
        args: &'a [Expr],
        params: &[InferTyId],
        ret: InferTyId,
        expected: Option<InferTyId>,
        env: &Env,
    ) {
        let implied = match expected {
            Some(e) => self.implied_params(ret, e, params),
            None => Vec::new(),
        };
        for closures in [false, true] {
            if closures {
                self.cx.solve_obligations(self.bc.sema);
            }
            for (i, (arg, &pt)) in args.iter().zip(params).enumerate() {
                if matches!(arg.kind, ExprKind::Closure { .. }) != closures {
                    continue;
                }
                let want = implied.get(i).copied().flatten();
                let at = self.check_expr(arg, env, want.or(Some(pt)));
                let target = self.coercion_target(want);
                self.coerce(at, target.unwrap_or(pt));
                if let Some(t) = target {
                    self.try_unify(pt, t);
                }
                if closures {
                    self.cx.solve_obligations(self.bc.sema);
                }
            }
        }
        self.lower_all(args.get(params.len()..).unwrap_or(&[]), env);
    }

    /// The parameter types a call has if its result type is `expected`, without requiring it.
    fn implied_params(
        &mut self,
        ret: InferTyId,
        expected: InferTyId,
        params: &[InferTyId],
    ) -> Vec<Option<InferTyId>> {
        enum Implied {
            Ty(TypeId),
            Node(InferTyId),
        }
        let snap = self.cx.snapshot_light();
        let nodes = self.cx.node_count();
        let mut implied: Vec<Option<Implied>> = Vec::with_capacity(params.len());
        if self.cx.unify(self.bc.sema, ret, expected).is_ok() {
            for &p in params {
                let r = self.cx.resolve_shallow(p);
                implied.push(match self.cx.materialize(self.bc.sema, r, Span::DUMMY) {
                    Some(t) => Some(Implied::Ty(t)),
                    // A node made since the snapshot does not survive it.
                    None => ((r.0 as usize) < nodes).then_some(Implied::Node(r)),
                });
            }
        }
        self.cx.rollback_light(snap);
        implied
            .into_iter()
            .map(|i| {
                i.map(|i| match i {
                    Implied::Ty(t) => self.cx.concrete(t),
                    Implied::Node(n) => n,
                })
            })
            .collect()
    }
}
