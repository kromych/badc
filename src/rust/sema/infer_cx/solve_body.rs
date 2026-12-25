//! Types of a function body, solved over the whole body.
//!
//! Each expression is visited once and has one type, so a later statement can determine the
//! type of an earlier binding. As in rustc's `FnCtxt`, an expected type flows into call
//! arguments, closure arguments are checked after the others, and branches coerce to one type.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::types::*;

use super::super::body::BodyChecker;
use super::env::Env;
use super::solve_expr::{
    LocalConstraintSolver, SolvedCallMap, expr_key, pat_key, vec_macro_buffer,
};
use super::solve_path::Site;
use super::traits::{Obligation, TraitPredicate};
use super::{InferArg, InferConst, InferSubst, InferTy, InferTyId, VarKind};

/// Nesting beyond this leaves an expression's type open.
const MAX_EXPR_DEPTH: u32 = 512;
/// Rounds of resolving expressions that wait for the type of a subexpression.
const MAX_SETTLE_ROUNDS: usize = 16;

/// An enclosing loop or labeled block.
pub(super) struct BreakScope {
    label: Option<String>,
    is_loop: bool,
    ty: InferTyId,
    broken: bool,
}

/// The function-like body being checked: what `return`, `?`, and `break` refer to.
#[derive(Default)]
pub(super) struct FnScope {
    try_target: Option<InferTyId>,
    breaks: Vec<BreakScope>,
}

/// A method call, field access, or dereference whose operand has no type yet.
pub(super) struct Stalled<'a> {
    expr: &'a Expr,
    base: &'a Expr,
    env: Env,
    ty: InferTyId,
    fn_ret: Option<InferTyId>,
    try_target: Option<InferTyId>,
    mod_id: usize,
}

/// The common type of the branches of an `if` or `match`.
struct Branches {
    target: Option<InferTyId>,
    ty: Option<InferTyId>,
}

/// The signature of a callable value.
pub(super) struct CallSig {
    params: Vec<InferTyId>,
    ret: InferTyId,
    is_variadic: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    Int,
    Float,
    Bool,
    Other,
}

/// Solves the types of the expressions and bindings of `body`, whose parameters are in scope
/// in `bc`. `ret` is the declared return type unless that is `impl Trait`.
pub(in crate::rust::sema) fn solve_body_types(
    bc: &mut BodyChecker<'_>,
    body: &Block,
    ret: Option<TypeId>,
) -> SolvedCallMap {
    let mut solver = LocalConstraintSolver::new(bc);
    solver.start_whole_body();
    let ret_ty = solver.declared_ret(ret);
    solver.current_fn_ret = Some(ret_ty);
    let ty = solver.infer_block(None, body, &Env::default(), Some(ret_ty));
    solver.coerce(ty, ret_ty);
    solver.settle();
    solver.finalize_call_map()
}

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    fn declared_ret(&mut self, ret: Option<TypeId>) -> InferTyId {
        if let Some(t) = ret {
            return self.cx.concrete(t);
        }
        match self.bc.rpit_ret_te.clone() {
            Some((te, mod_id)) => {
                let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                self.cx
                    .lower_type_expr(self.bc.sema, &te, mod_id, cur_self, &InferSubst::default())
            }
            None => self.cx.fresh_ty_var(),
        }
    }

    /// Resolves what waited for a type, then applies integer and float fallback.
    fn settle(&mut self) {
        self.settle_stalled();
        while self.apply_param_bounds() {
            self.settle_stalled();
        }
        self.cx.apply_numeric_fallback();
        self.settle_stalled();
        // A cast that coerces constrains its operand, after the fallback.
        let conflict = self.had_conflict;
        for (from, to) in core::mem::take(&mut self.casts) {
            self.coerce(from, to);
        }
        self.had_conflict = conflict;
        self.settle_stalled();
        for s in core::mem::take(&mut self.stalled) {
            self.with_scope_of(&s, |this| this.infer_unvisited_args(s.expr, &s.env));
        }
        self.cx.solve_obligations(self.bc.sema);
        self.cx.apply_numeric_fallback();
        self.cx.solve_obligations(self.bc.sema);
    }

    fn settle_stalled(&mut self) {
        for _ in 0..MAX_SETTLE_ROUNDS {
            self.cx.solve_obligations(self.bc.sema);
            let mut progress = self.drain_try_err_constraints() | self.settle_coercions();
            for s in core::mem::take(&mut self.stalled) {
                let ready = self
                    .cx
                    .expr_ty(expr_key(s.base))
                    .is_some_and(|t| !self.is_general_var(t));
                let solved = if ready {
                    self.with_scope_of(&s, |this| this.infer_place(s.expr, &s.env, None))
                } else {
                    None
                };
                match solved {
                    Some(t) => {
                        progress = true;
                        self.try_unify(s.ty, t);
                    }
                    None => self.stalled.push(s),
                }
            }
            if !progress {
                break;
            }
        }
    }

    fn with_scope_of<R>(&mut self, s: &Stalled<'a>, f: impl FnOnce(&mut Self) -> R) -> R {
        let ret = core::mem::replace(&mut self.current_fn_ret, s.fn_ret);
        let scope = core::mem::take(&mut self.fn_scope);
        self.fn_scope.try_target = s.try_target;
        let mod_id = core::mem::replace(&mut self.bc.mod_id, s.mod_id);
        let out = f(self);
        self.bc.mod_id = mod_id;
        self.fn_scope = scope;
        self.current_fn_ret = ret;
        out
    }

    pub(super) fn is_never(&self, ty: InferTyId) -> bool {
        let r = self.cx.resolve_shallow(ty);
        matches!(self.cx.node(r), InferTy::Concrete(ct) if *ct == TY_NEVER)
    }

    pub(super) fn is_general_var(&self, ty: InferTyId) -> bool {
        let r = self.cx.resolve_shallow(ty);
        matches!(
            self.cx.node(r),
            InferTy::Var(v)
                if matches!(self.cx.var_kind(*v), VarKind::General | VarKind::MaybeUnsized)
        )
    }

    pub(super) fn is_int_var(&self, ty: InferTyId) -> bool {
        matches!(
            self.cx.node(self.cx.resolve_shallow(ty)),
            InferTy::Var(v) if self.cx.var_kind(*v) == VarKind::Int
        )
    }

    /// `expected` as a type to coerce to. A variable, an opaque type, or an unsized type only
    /// describes the value.
    pub(super) fn coercion_target(&self, expected: Option<InferTyId>) -> Option<InferTyId> {
        expected.filter(|&e| match self.cx.node(self.cx.resolve_shallow(e)) {
            InferTy::Var(_) | InferTy::Slice(_) | InferTy::Opaque { .. } => false,
            InferTy::Concrete(ct) => !self.bc.sema.types.is_unsized(*ct),
            _ => true,
        })
    }

    pub(super) fn try_unify(&mut self, a: InferTyId, b: InferTyId) -> bool {
        let snap = self.cx.snapshot_light();
        let ok = self.cx.unify(self.bc.sema, a, b).is_ok();
        if !ok {
            self.cx.rollback_light(snap);
        }
        ok
    }

    /// The type a type expression in this body denotes, with a variable for each `_`.
    pub(super) fn lower_local_type(&mut self, te: &TypeExpr) -> InferTyId {
        let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
        self.cx.lower_type_expr(
            self.bc.sema,
            te,
            self.bc.mod_id,
            cur_self,
            &InferSubst::default(),
        )
    }

    /// The type of `expr` where a value of type `expected` is wanted. The caller coerces.
    pub(super) fn check_expr(
        &mut self,
        expr: &'a Expr,
        env: &Env,
        expected: Option<InferTyId>,
    ) -> InferTyId {
        let key = expr_key(expr);
        if let Some(ty) = self.cx.expr_ty(key) {
            return ty;
        }
        let ty = if self.depth < MAX_EXPR_DEPTH {
            self.depth += 1;
            let ty = self.infer_expr(expr, env, expected);
            self.depth -= 1;
            ty
        } else {
            self.cx.fresh_ty_var()
        };
        self.cx.set_expr_ty(key, ty);
        self.record_expr(key, expr.span, ty)
    }

    fn lower_coerced(&mut self, expr: &'a Expr, env: &Env, target: InferTyId) {
        let ty = self.check_expr(expr, env, Some(target));
        self.coerce(ty, target);
    }

    fn unit(&mut self) -> InferTyId {
        self.cx.concrete(TY_UNIT)
    }

    fn future_of(&mut self, output: InferTyId) -> InferTyId {
        let Some(trait_id) = self.bc.sema.core_trait_id("future", "Future") else {
            return self.cx.fresh_ty_var();
        };
        let bound = TraitPredicate {
            self_ty: self.cx.fresh_ty_var(),
            trait_id,
            args: Vec::new(),
            assoc_eqs: vec![(String::from("Output"), output)],
        };
        self.cx.alloc(InferTy::Opaque {
            bounds: vec![bound],
            fn_sig: None,
            underlying: None,
        })
    }

    fn never(&mut self) -> InferTyId {
        self.cx.concrete(TY_NEVER)
    }

    fn infer_expr(&mut self, expr: &'a Expr, env: &Env, expected: Option<InferTyId>) -> InferTyId {
        match &expr.kind {
            ExprKind::Block { label, block, .. } => {
                self.infer_block(label.as_deref(), block, env, expected)
            }
            ExprKind::Path { segs, args } => {
                let site = Site::of(expr, args.ty_args());
                self.infer_path(segs, args, env, site)
                    .unwrap_or_else(|| self.cx.fresh_ty_var())
            }
            ExprKind::QualifiedPath(qp) => self
                .infer_qualified(qp, Site::of(expr, &qp.ty_args))
                .unwrap_or_else(|| self.cx.fresh_ty_var()),
            ExprKind::ConstBlock(block) => {
                let ty = self.cx.fresh_ty_var();
                self.in_fn_scope(ty, |this| this.infer_block(None, block, env, expected))
            }
            ExprKind::If { .. } | ExprKind::IfLet(_) => self.infer_if(expr, env, expected),
            ExprKind::Match { scrutinee, arms } => self.infer_match(scrutinee, arms, env, expected),
            ExprKind::Let { .. } => {
                self.infer_cond(expr, &mut env.clone());
                self.cx.concrete(TY_BOOL)
            }
            ExprKind::Loop { .. }
            | ExprKind::While(_)
            | ExprKind::WhileLet(_)
            | ExprKind::For(_) => self.infer_loop(expr, env, expected),
            ExprKind::Break { label, value } => {
                self.infer_break(label.as_deref(), value.as_deref(), env)
            }
            ExprKind::Continue { .. } => self.never(),
            ExprKind::Return { value } => {
                let ret = self
                    .current_fn_ret
                    .unwrap_or_else(|| self.cx.fresh_ty_var());
                match value {
                    Some(v) => self.lower_coerced(v, env, ret),
                    None => {
                        let unit = self.unit();
                        self.coerce(unit, ret);
                    }
                }
                self.never()
            }
            ExprKind::Closure {
                params, ret, body, ..
            } => self.infer_closure(params, ret.as_deref(), body, env, expected),
            ExprKind::Async(ae) => {
                let out = match ae.ret.as_deref() {
                    Some(te) => self.lower_local_type(te),
                    None => self.cx.fresh_ty_var(),
                };
                self.in_fn_scope(out, |this| {
                    let ty = this.infer_block(None, &ae.body, env, Some(out));
                    this.coerce(ty, out);
                });
                self.future_of(out)
            }
            ExprKind::TryBlock(tb) => {
                let out = match tb.ty.as_deref() {
                    Some(te) => self.lower_local_type(te),
                    None => self.cx.fresh_ty_var(),
                };
                let prev = self.fn_scope.try_target.replace(out);
                let ty = self.infer_block(None, &tb.body, env, None);
                self.fn_scope.try_target = prev;
                self.push_projection("ops", "Try", "Output", out, Vec::new(), ty);
                out
            }
            ExprKind::Assign { lhs, rhs } => {
                self.infer_assign(lhs, rhs, env);
                self.unit()
            }
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                self.infer_operator(*op, lhs, rhs, env, true);
                self.unit()
            }
            ExprKind::Binary { op, lhs, rhs } => self.infer_operator(*op, lhs, rhs, env, false),
            ExprKind::Unary { op, expr: inner } => {
                self.infer_unary(expr, *op, inner, env, expected)
            }
            ExprKind::Cast { expr: inner, ty } => self.infer_cast(inner, ty, env),
            ExprKind::Tuple(es) if !es.is_empty() => {
                let wanted = expected
                    .and_then(|e| self.tuple_elem_tys(e))
                    .filter(|ts| ts.len() == es.len());
                let elems = es
                    .iter()
                    .enumerate()
                    .map(|(i, e)| {
                        let want = wanted.as_ref().map(|w| w[i]);
                        let ty = self.check_expr(e, env, want);
                        match self.coercion_target(want) {
                            Some(w) => {
                                self.coerce(ty, w);
                                w
                            }
                            None => ty,
                        }
                    })
                    .collect();
                self.cx.alloc(InferTy::Tuple(elems))
            }
            ExprKind::Array(es) => {
                let want = self.expected_elem(expected);
                let mut elem = self.branches(want);
                for e in es {
                    self.lower_branch(&mut elem, e, env);
                }
                let elem = elem.ty.unwrap_or_else(|| self.cx.fresh_ty_var());
                let len = InferConst::Concrete(es.len() as i128);
                self.cx.alloc(InferTy::Array { elem, len })
            }
            ExprKind::ArrayRepeat { value, count } => {
                let want = self.expected_elem(expected);
                let ty = self.check_expr(value, env, want);
                let elem = match self.coercion_target(want) {
                    Some(w) => {
                        self.coerce(ty, w);
                        w
                    }
                    None => ty,
                };
                let len = self.cx.lower_const_expr(
                    self.bc.sema,
                    count,
                    self.bc.mod_id,
                    &InferSubst::default(),
                );
                self.cx.alloc(InferTy::Array { elem, len })
            }
            ExprKind::StructLit(se) => self.infer_struct_lit(se, env, expected),
            ExprKind::Call { callee, args } => self.infer_call(expr, callee, args, env, expected),
            ExprKind::MethodCall(mc) => self.infer_or_stall(expr, &mc.receiver, env, expected),
            ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => {
                self.infer_or_stall(expr, base, env, expected)
            }
            ExprKind::FormatPrint(fp) => {
                self.lower_all(&fp.args, env);
                self.unit()
            }
            ExprKind::FormatWrite(fw) => {
                let _ = self.lower_value_expr(&fw.target, env);
                self.lower_all(&fw.args, env);
                self.lower_value_expr_inner(expr, env)
            }
            ExprKind::Panic(p) => {
                self.lower_all(&p.args, env);
                self.never()
            }
            ExprKind::AssertEq(ae) => {
                let l = self.lower_value_expr(&ae.lhs, env);
                let r = self.lower_value_expr(&ae.rhs, env);
                if self.relate_operands(BinOpKind::Eq, l, r).is_none() {
                    self.operator_output(BinOpKind::Eq, l, r, false);
                }
                self.unit()
            }
            ExprKind::OffsetOf { .. } => self.cx.concrete(TY_USIZE),
            ExprKind::InlineAsm(asm) => {
                self.lower_asm_operands(&asm.operands, env);
                if asm.options.noreturn {
                    self.never()
                } else {
                    self.unit()
                }
            }
            _ => self.lower_value_expr_inner(expr, env),
        }
    }

    pub(super) fn lower_all(&mut self, es: &'a [Expr], env: &Env) {
        for e in es {
            let _ = self.lower_value_expr(e, env);
        }
    }

    fn lower_asm_operands(&mut self, operands: &'a [AsmOperandSpec], env: &Env) {
        for o in operands {
            match &o.kind {
                AsmOperandKind::In { expr, .. } | AsmOperandKind::Const(expr) => {
                    let _ = self.lower_value_expr(expr, env);
                }
                AsmOperandKind::Out { expr, .. } => {
                    if let Some(e) = expr {
                        let _ = self.lower_value_expr(e, env);
                    }
                }
                AsmOperandKind::InOut {
                    in_expr, output, ..
                } => {
                    let _ = self.lower_value_expr(in_expr, env);
                    if let AsmOutput::Place(e) = output {
                        let _ = self.lower_value_expr(e, env);
                    }
                }
                AsmOperandKind::Label(block) => {
                    let _ = self.infer_block(None, block, env, None);
                }
                AsmOperandKind::Sym(_) => {}
            }
        }
    }

    /// Runs `f` for the body of a closure or `async` block that returns `ret`.
    fn in_fn_scope<R>(&mut self, ret: InferTyId, f: impl FnOnce(&mut Self) -> R) -> R {
        let prev_ret = self.current_fn_ret.replace(ret);
        let prev = core::mem::take(&mut self.fn_scope);
        let out = f(self);
        self.fn_scope = prev;
        self.current_fn_ret = prev_ret;
        out
    }

    pub(super) fn try_target(&self) -> Option<InferTyId> {
        self.fn_scope.try_target.or(self.current_fn_ret)
    }

    fn infer_block(
        &mut self,
        label: Option<&str>,
        block: &'a Block,
        env: &Env,
        expected: Option<InferTyId>,
    ) -> InferTyId {
        let outer = self.bc.mod_id;
        self.bc.mod_id = self.bc.sema.block_scope(outer, block);
        let labeled = label.map(|l| {
            let ty = self
                .coercion_target(expected)
                .unwrap_or_else(|| self.cx.fresh_ty_var());
            self.fn_scope.breaks.push(BreakScope {
                label: Some(String::from(l)),
                is_loop: false,
                ty,
                broken: false,
            });
            ty
        });
        let mut env = env.clone();
        let mut diverges = false;
        let mut buffer = self
            .coercion_target(expected)
            .and_then(|want| Some((vec_macro_buffer(block)?, want)));
        for st in &block.stmts {
            diverges |= self.infer_stmt(st, &mut env);
            // The elements of `vec!` coerce to the element type expected of the vector.
            if let Some((name, want)) = buffer
                && let Some(ty) = env.get(name)
            {
                self.try_unify(ty, want);
                buffer = None;
            }
        }
        let mut ty = match block.tail.as_deref() {
            Some(t) => {
                let ty = self.check_expr(t, &env, expected);
                if diverges { self.never() } else { ty }
            }
            None if diverges => self.never(),
            None => self.unit(),
        };
        if let Some(bty) = labeled
            && self.fn_scope.breaks.pop().is_some_and(|s| s.broken)
        {
            self.coerce(ty, bty);
            ty = bty;
        }
        self.bc.mod_id = outer;
        ty
    }

    /// Checks a statement; returns whether control cannot pass it.
    fn infer_stmt(&mut self, st: &'a Stmt, env: &mut Env) -> bool {
        match &st.kind {
            StmtKind::Let(ls) => {
                let ann = ls.ty.as_ref().map(|te| self.lower_local_type(te));
                let mut diverges = false;
                let mut ty = ann;
                if let Some(init) = &ls.init {
                    let ity = self.check_expr(init, env, ann);
                    diverges = self.is_never(ity) && ls.else_blk.is_none();
                    match ann {
                        Some(a) => self.coerce(ity, a),
                        None if !self.is_never(ity) => ty = Some(ity),
                        None => {}
                    }
                }
                let ty = ty.unwrap_or_else(|| self.cx.fresh_ty_var());
                self.cx.solve_obligations(self.bc.sema);
                if let Some(eb) = &ls.else_blk {
                    let _ = self.infer_block(None, eb, env, None);
                }
                self.record_expr(pat_key(&ls.pat), ls.pat.span, ty);
                self.bind_pat_into_env(&ls.pat, ty, env);
                diverges
            }
            StmtKind::Expr { expr, has_semi } => {
                let ty = self.lower_value_expr(expr, env);
                if !has_semi {
                    let unit = self.unit();
                    self.coerce(ty, unit);
                }
                self.cx.solve_obligations(self.bc.sema);
                self.is_never(ty)
            }
        }
    }

    /// Checks a condition; the bindings of its `let`s extend `env`.
    fn infer_cond(&mut self, cond: &'a Expr, env: &mut Env) {
        match &cond.kind {
            ExprKind::Let { pat, scrutinee } => {
                let ty = self.lower_value_expr(scrutinee, env);
                self.cx.solve_obligations(self.bc.sema);
                self.bind_pat_into_env(pat, ty, env);
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                self.infer_cond(lhs, env);
                self.infer_cond(rhs, env);
            }
            _ => {
                let b = self.cx.concrete(TY_BOOL);
                self.lower_coerced(cond, env, b);
            }
        }
    }

    fn branches(&self, expected: Option<InferTyId>) -> Branches {
        Branches {
            target: self.coercion_target(expected),
            ty: None,
        }
    }

    fn add_branch(&mut self, br: &mut Branches, ty: InferTyId) {
        if self.is_never(ty) {
            return;
        }
        br.ty = Some(match (br.target, br.ty) {
            (Some(t), _) => {
                self.coerce(ty, t);
                t
            }
            (None, None) => ty,
            (None, Some(prev)) => {
                if self.try_unify(prev, ty) {
                    prev
                } else {
                    self.coerce_infer_lub(prev, ty).unwrap_or(prev)
                }
            }
        });
    }

    fn lower_branch(&mut self, br: &mut Branches, e: &'a Expr, env: &Env) {
        let ty = self.check_expr(e, env, br.target.or(br.ty));
        self.add_branch(br, ty);
    }

    fn infer_if(&mut self, expr: &'a Expr, env: &Env, expected: Option<InferTyId>) -> InferTyId {
        let mut then_env = env.clone();
        let (then_blk, else_expr) = match &expr.kind {
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.infer_cond(cond, &mut then_env);
                (then_blk.as_ref(), else_expr.as_deref())
            }
            ExprKind::IfLet(il) => {
                let sty = self.lower_value_expr(&il.scrutinee, env);
                self.cx.solve_obligations(self.bc.sema);
                self.bind_pat_into_env(&il.pat, sty, &mut then_env);
                (&il.then_blk, il.else_expr.as_deref())
            }
            _ => return self.cx.fresh_ty_var(),
        };
        let Some(else_expr) = else_expr else {
            let unit = self.unit();
            let ty = self.infer_block(None, then_blk, &then_env, None);
            self.coerce(ty, unit);
            return unit;
        };
        let mut br = self.branches(expected);
        let ty = self.infer_block(None, then_blk, &then_env, br.target);
        self.add_branch(&mut br, ty);
        self.lower_branch(&mut br, else_expr, env);
        br.ty.unwrap_or_else(|| self.never())
    }

    fn infer_match(
        &mut self,
        scrutinee: &'a Expr,
        arms: &'a [MatchArm],
        env: &Env,
        expected: Option<InferTyId>,
    ) -> InferTyId {
        let sty = self.lower_value_expr(scrutinee, env);
        self.cx.solve_obligations(self.bc.sema);
        // Every pattern constrains the scrutinee before any arm uses its bindings.
        let envs: Vec<Env> = arms
            .iter()
            .map(|arm| {
                let mut aenv = env.clone();
                self.bind_pat_into_env(&arm.pat, sty, &mut aenv);
                aenv
            })
            .collect();
        let mut br = self.branches(expected);
        for (arm, mut aenv) in arms.iter().zip(envs) {
            if let Some(g) = &arm.guard {
                self.infer_cond(g, &mut aenv);
            }
            self.lower_branch(&mut br, &arm.body, &aenv);
        }
        br.ty.unwrap_or_else(|| self.never())
    }

    fn infer_loop(&mut self, expr: &'a Expr, env: &Env, expected: Option<InferTyId>) -> InferTyId {
        let unit = self.unit();
        let mut benv = env.clone();
        let (label, body, ty) = match &expr.kind {
            ExprKind::Loop { label, body } => {
                let ty = self
                    .coercion_target(expected)
                    .unwrap_or_else(|| self.cx.fresh_ty_var());
                (label, body.as_ref(), ty)
            }
            ExprKind::While(w) => {
                self.infer_cond(&w.cond, &mut benv);
                (&w.label, &w.body, unit)
            }
            ExprKind::WhileLet(w) => {
                let sty = self.lower_value_expr(&w.scrutinee, env);
                self.cx.solve_obligations(self.bc.sema);
                self.bind_pat_into_env(&w.pat, sty, &mut benv);
                (&w.label, &w.body, unit)
            }
            ExprKind::For(f) => {
                let ity = self.lower_value_expr(&f.iter, env);
                self.cx.solve_obligations(self.bc.sema);
                let item = self.for_item_ty(ity);
                self.bind_pat_into_env(&f.pat, item, &mut benv);
                (&f.label, &f.body, unit)
            }
            _ => return unit,
        };
        self.fn_scope.breaks.push(BreakScope {
            label: label.clone(),
            is_loop: true,
            ty,
            broken: false,
        });
        let bty = self.infer_block(None, body, &benv, None);
        self.coerce(bty, unit);
        let broken = self.fn_scope.breaks.pop().is_some_and(|s| s.broken);
        if matches!(expr.kind, ExprKind::Loop { .. }) && !broken {
            return self.never();
        }
        ty
    }

    fn infer_break(
        &mut self,
        label: Option<&str>,
        value: Option<&'a Expr>,
        env: &Env,
    ) -> InferTyId {
        let target = self
            .fn_scope
            .breaks
            .iter_mut()
            .rev()
            .find(|s| match label {
                Some(l) => s.label.as_deref() == Some(l),
                None => s.is_loop,
            })
            .map(|s| {
                s.broken = true;
                s.ty
            });
        let target = target.unwrap_or_else(|| self.cx.fresh_ty_var());
        match value {
            Some(v) => self.lower_coerced(v, env, target),
            None => {
                let unit = self.unit();
                self.coerce(unit, target);
            }
        }
        self.never()
    }

    fn infer_assign(&mut self, lhs: &'a Expr, rhs: &'a Expr, env: &Env) {
        let is_pattern = matches!(
            &lhs.kind,
            ExprKind::Tuple(_)
                | ExprKind::Array(_)
                | ExprKind::StructLit(_)
                | ExprKind::Call { .. }
        ) || is_underscore(lhs);
        if is_pattern {
            let ty = self.lower_value_expr(rhs, env);
            self.assign_to_pattern(lhs, ty, env);
        } else {
            let lty = self.lower_value_expr(lhs, env);
            self.lower_coerced(rhs, env, lty);
        }
    }

    /// Destructuring assignment: each place in `lhs` takes its part of a value of type `ty`.
    fn assign_to_pattern(&mut self, lhs: &'a Expr, ty: InferTyId, env: &Env) {
        match &lhs.kind {
            _ if is_underscore(lhs) || is_rest(lhs) => {}
            ExprKind::Tuple(es) if !es.iter().any(is_rest) => {
                if self.is_general_var(ty) {
                    let elems = es.iter().map(|_| self.cx.fresh_ty_var()).collect();
                    let tup = self.cx.alloc(InferTy::Tuple(elems));
                    self.try_unify(ty, tup);
                }
                let elems = self.tuple_elem_tys(ty).unwrap_or_default();
                for (e, t) in es.iter().zip(elems) {
                    self.assign_to_pattern(e, t, env);
                }
            }
            ExprKind::Array(es) => {
                if let Some(elem) = self.expected_elem(Some(ty)) {
                    for e in es {
                        self.assign_to_pattern(e, elem, env);
                    }
                }
            }
            ExprKind::Tuple(_) | ExprKind::StructLit(_) | ExprKind::Call { .. } => {}
            _ => {
                let lty = self.lower_value_expr(lhs, env);
                self.coerce(ty, lty);
            }
        }
    }

    fn infer_closure(
        &mut self,
        params: &'a [ClosureParam],
        ret: Option<&TypeExpr>,
        body: &'a Expr,
        env: &Env,
        expected: Option<InferTyId>,
    ) -> InferTyId {
        let sig = expected.and_then(|e| self.expected_closure_sig(e, params.len()));
        let mut ptys = Vec::with_capacity(params.len());
        for (i, p) in params.iter().enumerate() {
            let want = sig.as_ref().map(|(ps, _)| ps[i]);
            ptys.push(match (&p.ty, want) {
                (Some(te), want) => {
                    let ty = self.lower_local_type(te);
                    if let Some(w) = want {
                        self.try_unify(ty, w);
                    }
                    ty
                }
                (None, Some(w)) => w,
                (None, None) => self.cx.fresh_ty_var(),
            });
        }
        let ret_ty = match (ret, sig) {
            (Some(te), _) => self.lower_local_type(te),
            (None, Some((_, r))) => r,
            (None, None) => self.cx.fresh_ty_var(),
        };
        let mut cenv = env.clone();
        for (p, &ty) in params.iter().zip(&ptys) {
            self.bind_pat_into_env(&p.pat, ty, &mut cenv);
        }
        self.in_fn_scope(ret_ty, |this| this.lower_coerced(body, &cenv, ret_ty));
        self.cx.solve_obligations(self.bc.sema);
        self.cx.alloc(InferTy::FnSig {
            params: ptys,
            ret: ret_ty,
            ptr: None,
        })
    }

    /// The signature expected of a closure: that of its expected type, or of a pending `Fn`
    /// bound on it.
    fn expected_closure_sig(
        &mut self,
        expected: InferTyId,
        arity: usize,
    ) -> Option<(Vec<InferTyId>, InferTyId)> {
        let e = self.cx.resolve_shallow(expected);
        let sig = match self.cx.node(e).clone() {
            InferTy::FnSig { params, ret, .. } => Some((params, ret)),
            InferTy::Opaque { fn_sig, .. } => fn_sig,
            InferTy::Concrete(ct) => self.cx.concrete_fn_sig(self.bc.sema, ct),
            InferTy::Var(_) => {
                let bound = self.cx.obligations.iter().find_map(|o| match o {
                    Obligation::FnBound {
                        self_ty,
                        params,
                        ret,
                        is_async,
                    } if self.cx.resolve_shallow(*self_ty) == e => {
                        Some((params.clone(), (!is_async).then_some(*ret)))
                    }
                    _ => None,
                });
                bound.map(|(ps, r)| (ps, r.unwrap_or_else(|| self.cx.fresh_ty_var())))
            }
            _ => None,
        };
        sig.filter(|(ps, _)| ps.len() == arity)
    }

    fn infer_call(
        &mut self,
        expr: &'a Expr,
        callee: &'a Expr,
        args: &'a [Expr],
        env: &Env,
        expected: Option<InferTyId>,
    ) -> InferTyId {
        // The type arguments of a named callee are those of the call.
        let named = match &callee.kind {
            ExprKind::Path { segs, args: pa } => {
                self.infer_path(segs, pa, env, Site::of(expr, pa.ty_args()))
            }
            ExprKind::QualifiedPath(qp) => self.infer_qualified(qp, Site::of(expr, &qp.ty_args)),
            _ => None,
        };
        let cty = match named {
            Some(ty) => {
                self.cx.set_expr_ty(expr_key(callee), ty);
                ty
            }
            None => self.lower_value_expr(callee, env),
        };
        if let Some(sig) = self.callable_sig(cty)
            && (sig.params.len() == args.len() || sig.is_variadic && sig.params.len() < args.len())
        {
            self.check_args(args, &sig.params, sig.ret, expected, env);
            return sig.ret;
        }
        self.lower_all(args, env);
        let ret = self.cx.fresh_ty_var();
        if self.is_general_var(cty) {
            let params = args
                .iter()
                .filter_map(|a| self.cx.expr_ty(expr_key(a)))
                .collect();
            let sig = self.cx.alloc(InferTy::FnSig {
                params,
                ret,
                ptr: None,
            });
            self.try_unify(cty, sig);
        }
        ret
    }

    /// The signature of a callable value, reached through references and smart pointers.
    pub(super) fn callable_sig(&mut self, ty: InferTyId) -> Option<CallSig> {
        let mut cur = self.cx.resolve_shallow(ty);
        for _ in 0..8 {
            let next = match self.cx.node(cur).clone() {
                InferTy::FnSig { params, ret, ptr } => {
                    return Some(CallSig {
                        params,
                        ret,
                        is_variadic: ptr.is_some_and(|p| p.is_variadic),
                    });
                }
                InferTy::Opaque {
                    fn_sig: Some((params, ret)),
                    ..
                } => {
                    return Some(CallSig {
                        params,
                        ret,
                        is_variadic: false,
                    });
                }
                InferTy::Concrete(ct)
                | InferTy::Opaque {
                    underlying: Some(ct),
                    ..
                } => match self.cx.concrete_fn_sig(self.bc.sema, ct) {
                    Some((params, ret)) => {
                        let is_variadic = matches!(
                            self.bc.sema.types.get(ct),
                            TypeKind::FnPtr(fp) if fp.is_variadic
                        );
                        return Some(CallSig {
                            params,
                            ret,
                            is_variadic,
                        });
                    }
                    None => self.step_concrete_deref(ct)?,
                },
                InferTy::Ref { inner, .. } => inner,
                InferTy::Adt { .. } => self.step_infer_deref(cur)?,
                _ => return None,
            };
            cur = self.cx.resolve_shallow(next);
        }
        None
    }

    /// Visits the arguments no signature was applied to.
    fn infer_unvisited_args(&mut self, expr: &'a Expr, env: &Env) {
        let args = match &expr.kind {
            ExprKind::Call { args, .. } => args.as_slice(),
            ExprKind::MethodCall(mc) => mc.args.as_slice(),
            ExprKind::Index { index, .. } => core::slice::from_ref(index.as_ref()),
            _ => return,
        };
        self.lower_all(args, env);
    }

    /// Checks an expression that depends on the type of `base`, once that type is known.
    fn infer_or_stall(
        &mut self,
        expr: &'a Expr,
        base: &'a Expr,
        env: &Env,
        expected: Option<InferTyId>,
    ) -> InferTyId {
        let bty = self.lower_value_expr(base, env);
        self.cx.solve_obligations(self.bc.sema);
        if self.is_general_var(bty) && self.apply_param_bounds() {
            self.cx.solve_obligations(self.bc.sema);
        }
        if !self.is_general_var(bty)
            && let Some(ty) = self.infer_place(expr, env, expected)
        {
            return ty;
        }
        let ty = self.cx.fresh_ty_var();
        self.stalled.push(Stalled {
            expr,
            base,
            env: env.clone(),
            ty,
            fn_ret: self.current_fn_ret,
            try_target: self.fn_scope.try_target,
            mod_id: self.bc.mod_id,
        });
        if let ExprKind::MethodCall(mc) = &expr.kind {
            for a in &mc.args {
                if !matches!(a.kind, ExprKind::Closure { .. }) {
                    let _ = self.lower_value_expr(a, env);
                }
            }
        }
        ty
    }

    /// The type of an expression that depends on the type of an operand, which is known.
    fn infer_place(
        &mut self,
        expr: &'a Expr,
        env: &Env,
        expected: Option<InferTyId>,
    ) -> Option<InferTyId> {
        match &expr.kind {
            ExprKind::MethodCall(mc) => {
                let recv = self.cx.expr_ty(expr_key(&mc.receiver))?;
                let site = Site::of(expr, &mc.ty_args);
                let (params, ret) = self.method_sig(recv, &mc.method, &mc.args, env, site)?;
                self.check_args(&mc.args, &params, ret, expected, env);
                self.cx.solve_obligations(self.bc.sema);
                Some(ret)
            }
            ExprKind::Field { base, field } => {
                let base = self.cx.expr_ty(expr_key(base))?;
                self.field_ty(base, field)
            }
            ExprKind::Index { base, index } => {
                let base = self.cx.expr_ty(expr_key(base))?;
                let index = self.lower_value_expr(index, env);
                self.index_ty(base, index)
            }
            ExprKind::Unary { expr: inner, .. } => {
                let ty = self.cx.expr_ty(expr_key(inner))?;
                self.deref_ty(ty)
            }
            _ => None,
        }
    }

    fn infer_struct_lit(
        &mut self,
        se: &'a StructLitExpr,
        env: &Env,
        expected: Option<InferTyId>,
    ) -> InferTyId {
        let adt = self.resolve_pat_adt(&se.path);
        let ty = match &adt {
            Some(a) => a.ty,
            None => self.cx.fresh_ty_var(),
        };
        self.apply_explicit_args(ty, &se.ty_args);
        if let Some(e) = self.coercion_target(expected) {
            self.try_unify(ty, e);
        }
        for (name, fe) in &se.fields {
            let fty = adt
                .as_ref()
                .and_then(|a| self.pat_field_ty(a, Some(name), 0));
            match fty {
                Some(t) => self.lower_coerced(fe, env, t),
                None => {
                    let _ = self.lower_value_expr(fe, env);
                }
            }
        }
        if let Some(base) = se.base.as_deref() {
            let bty = self.check_expr(base, env, Some(ty));
            self.try_unify(bty, ty);
        }
        ty
    }

    fn infer_cast(&mut self, inner: &'a Expr, te: &TypeExpr, env: &Env) -> InferTyId {
        let ty = self.lower_local_type(te);
        let hint = self.weak_hint(inner, ty);
        let ity = self.check_expr(inner, env, hint);
        if let ExprKind::IntLit { suffix: None, .. } = inner.kind
            && let Some(hint) = hint
        {
            self.try_unify(ity, hint);
        }
        self.casts.push((ity, ty));
        ty
    }

    /// The expected type for `e` where `ty` is a suggestion that `e` need not have, as for the
    /// operand of a cast: a literal, an array, or a closure takes it, and a call does not.
    fn weak_hint(&mut self, e: &Expr, ty: InferTyId) -> Option<InferTyId> {
        match &e.kind {
            ExprKind::IntLit { suffix: None, .. } => {
                let t = self.concrete_of(ty)?;
                match self.bc.sema.types.get(t) {
                    TypeKind::Int(_) => Some(ty),
                    TypeKind::Char => Some(self.cx.concrete(TY_U8)),
                    TypeKind::Ptr { .. } | TypeKind::FnPtr(_) => Some(self.cx.concrete(TY_USIZE)),
                    _ => None,
                }
            }
            ExprKind::FloatLit(_)
            | ExprKind::Array(_)
            | ExprKind::ArrayRepeat { .. }
            | ExprKind::Closure { .. } => Some(ty),
            ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr,
            } => self.weak_hint(expr, ty),
            ExprKind::Block { block, .. } => self.weak_hint(block.tail.as_deref()?, ty),
            ExprKind::If { then_blk, .. } => self.weak_hint(then_blk.tail.as_deref()?, ty),
            ExprKind::Match { arms, .. } => self.weak_hint(&arms.first()?.body, ty),
            _ => None,
        }
    }

    fn infer_unary(
        &mut self,
        expr: &'a Expr,
        op: UnaryOp,
        inner: &'a Expr,
        env: &Env,
        expected: Option<InferTyId>,
    ) -> InferTyId {
        match op {
            UnaryOp::Deref => self.infer_or_stall(expr, inner, env, expected),
            UnaryOp::Neg | UnaryOp::Not => {
                let ity = self.check_expr(inner, env, expected);
                self.cx.solve_obligations(self.bc.sema);
                if let (Some(_), peeled) = self.scalar_of(ity) {
                    return peeled;
                }
                let name = if op == UnaryOp::Neg { "Neg" } else { "Not" };
                let out = self.cx.fresh_ty_var();
                self.push_projection("ops", name, "Output", ity, Vec::new(), out);
                out
            }
            _ => {
                // Only a place can have an unsized type.
                let hint = match expected.and_then(|e| self.pointee(e)) {
                    Some(ty) if self.is_unsized(ty) && !inner.is_place() => {
                        self.weak_hint(inner, ty)
                    }
                    pointee => pointee,
                };
                let ity = self.check_expr(inner, env, hint);
                let mutable = matches!(op, UnaryOp::AddrOfMut | UnaryOp::RawAddrOfMut);
                self.cx.alloc(match op {
                    UnaryOp::AddrOf | UnaryOp::AddrOfMut => InferTy::Ref {
                        mutable,
                        inner: ity,
                    },
                    _ => InferTy::Ptr {
                        mutable,
                        inner: ity,
                    },
                })
            }
        }
    }

    pub(super) fn pointee(&mut self, ty: InferTyId) -> Option<InferTyId> {
        let r = self.cx.resolve_shallow(ty);
        match *self.cx.node(r) {
            InferTy::Ref { inner, .. } | InferTy::Ptr { inner, .. } => Some(inner),
            InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => {
                    Some(self.cx.concrete(inner))
                }
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn expected_elem(&mut self, ty: Option<InferTyId>) -> Option<InferTyId> {
        let r = self.cx.resolve_shallow(ty?);
        match *self.cx.node(r) {
            InferTy::Slice(elem) | InferTy::Array { elem, .. } => Some(elem),
            InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                TypeKind::Slice(elem) | TypeKind::Array { elem, .. } => {
                    Some(self.cx.concrete(elem))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The scalar class of `ty`, and `ty` itself, seen through one reference.
    fn scalar_of(&mut self, ty: InferTyId) -> (Option<Scalar>, InferTyId) {
        let r = self.cx.resolve_shallow(ty);
        let peeled = match *self.cx.node(r) {
            InferTy::Ref { inner, .. } => self.cx.resolve_shallow(inner),
            InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                TypeKind::Ref { inner, .. } => self.cx.concrete(inner),
                _ => r,
            },
            _ => r,
        };
        let types = &self.bc.sema.types;
        let class = match self.cx.node(peeled) {
            InferTy::Var(v) => match self.cx.var_kind(*v) {
                VarKind::Int => Some(Scalar::Int),
                VarKind::Float => Some(Scalar::Float),
                _ => None,
            },
            InferTy::Ptr { .. } => Some(Scalar::Other),
            InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } => match types.get(*ct) {
                _ if types.is_int(*ct) => Some(Scalar::Int),
                _ if types.is_float(*ct) => Some(Scalar::Float),
                _ if *ct == TY_BOOL => Some(Scalar::Bool),
                TypeKind::Ptr { .. } | TypeKind::FnPtr(_) => Some(Scalar::Other),
                _ if *ct == TY_CHAR => Some(Scalar::Other),
                _ => None,
            },
            _ => None,
        };
        (class, peeled)
    }

    /// Checks a binary or compound-assignment operator and returns its result type. Operands
    /// of one builtin class have one type; any other pair goes through the operator's trait,
    /// whose impl can determine the right operand.
    fn infer_operator(
        &mut self,
        op: BinOpKind,
        lhs: &'a Expr,
        rhs: &'a Expr,
        env: &Env,
        assign: bool,
    ) -> InferTyId {
        if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
            let mut cenv = env.clone();
            self.infer_cond(lhs, &mut cenv);
            self.infer_cond(rhs, &mut cenv);
            return self.cx.concrete(TY_BOOL);
        }
        let lty = self.lower_value_expr(lhs, env);
        self.cx.solve_obligations(self.bc.sema);
        if self.scalar_of(lty).0.is_some() {
            let rty = self.lower_value_expr(rhs, env);
            self.cx.solve_obligations(self.bc.sema);
            return match self.relate_operands(op, lty, rty) {
                Some(ty) => ty,
                None => self.operator_output(op, lty, rty, assign),
            };
        }
        let rvar = self.cx.fresh_ty_var();
        let out = self.operator_output(op, lty, rvar, assign);
        self.cx.solve_obligations(self.bc.sema);
        self.lower_coerced(rhs, env, rvar);
        self.cx.solve_obligations(self.bc.sema);
        out
    }

    /// Unifies the operands of a builtin operator and returns its result type, or `None` when
    /// the operator's trait decides it.
    fn relate_operands(
        &mut self,
        op: BinOpKind,
        lty: InferTyId,
        rty: InferTyId,
    ) -> Option<InferTyId> {
        let (lc, l) = self.scalar_of(lty);
        let (rc, r) = self.scalar_of(rty);
        let (a, b) = (lc?, rc?);
        let is_shift = matches!(op, BinOpKind::Shl | BinOpKind::Shr);
        let compares = is_comparison(op);
        let builtin = match op {
            _ if compares => true,
            _ if is_shift => a == Scalar::Int && b == Scalar::Int,
            BinOpKind::BitAnd | BinOpKind::BitOr | BinOpKind::BitXor => {
                a == b && matches!(a, Scalar::Int | Scalar::Bool)
            }
            _ => a == b && matches!(a, Scalar::Int | Scalar::Float),
        };
        if !builtin {
            return None;
        }
        if !is_shift {
            self.try_unify(l, r);
        }
        Some(if compares {
            self.cx.concrete(TY_BOOL)
        } else {
            l
        })
    }

    pub(super) fn ref_target(&mut self, ty: InferTyId) -> Option<InferTyId> {
        let r = self.cx.resolve_shallow(ty);
        match *self.cx.node(r) {
            InferTy::Ref { inner, .. } => Some(inner),
            InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                TypeKind::Ref { inner, .. } => Some(self.cx.concrete(inner)),
                _ => None,
            },
            _ => None,
        }
    }

    fn operator_output(
        &mut self,
        op: BinOpKind,
        lty: InferTyId,
        rty: InferTyId,
        assign: bool,
    ) -> InferTyId {
        let (module, name) = match op {
            BinOpKind::Add => ("ops", "Add"),
            BinOpKind::Sub => ("ops", "Sub"),
            BinOpKind::Mul => ("ops", "Mul"),
            BinOpKind::Div => ("ops", "Div"),
            BinOpKind::Rem => ("ops", "Rem"),
            BinOpKind::BitAnd => ("ops", "BitAnd"),
            BinOpKind::BitOr => ("ops", "BitOr"),
            BinOpKind::BitXor => ("ops", "BitXor"),
            BinOpKind::Shl => ("ops", "Shl"),
            BinOpKind::Shr => ("ops", "Shr"),
            BinOpKind::Eq | BinOpKind::Ne => ("cmp", "PartialEq"),
            BinOpKind::Lt | BinOpKind::Le | BinOpKind::Gt | BinOpKind::Ge => ("cmp", "PartialOrd"),
            BinOpKind::LogAnd | BinOpKind::LogOr => return self.cx.concrete(TY_BOOL),
        };
        let args = vec![InferArg::Type(rty)];
        if !assign && module == "ops" {
            let out = self.cx.fresh_ty_var();
            self.push_projection(module, name, "Output", lty, args, out);
            return out;
        }
        let assigned = alloc::format!("{name}Assign");
        let name = if assign { &assigned } else { name };
        if let Some(trait_id) = self.bc.sema.core_trait_id(module, name) {
            let pred = TraitPredicate::new(lty, trait_id, args);
            self.cx.register(Obligation::Trait(pred));
        }
        if assign {
            self.unit()
        } else {
            self.cx.concrete(TY_BOOL)
        }
    }

    /// Requires `<self_ty as module::name<args>>::assoc == target`.
    pub(super) fn push_projection(
        &mut self,
        module: &str,
        name: &str,
        assoc: &str,
        self_ty: InferTyId,
        trait_args: Vec<InferArg>,
        target: InferTyId,
    ) {
        if let Some(trait_id) = self.bc.sema.core_trait_id(module, name) {
            self.cx.register(Obligation::Projection {
                target,
                self_ty,
                trait_id: Some(trait_id),
                trait_args,
                assoc: String::from(assoc),
            });
        }
    }
}

fn is_comparison(op: BinOpKind) -> bool {
    matches!(
        op,
        BinOpKind::Eq
            | BinOpKind::Ne
            | BinOpKind::Lt
            | BinOpKind::Le
            | BinOpKind::Gt
            | BinOpKind::Ge
    )
}

fn is_underscore(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Path { segs, .. } if segs.len() == 1 && segs[0] == "_")
}

fn is_rest(e: &Expr) -> bool {
    matches!(
        &e.kind,
        ExprKind::Range {
            start: None,
            end: None,
            ..
        }
    )
}
