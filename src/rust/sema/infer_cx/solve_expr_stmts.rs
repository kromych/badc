//! Statement, control-flow, and pattern constraint collection for `LocalConstraintSolver`.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::token::FloatSuffix;
use crate::rust::types::*;

use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::queries::{
    block_mentions_names, collect_pat_names, expr_mentions_names, stmts_mention_names,
};
use super::solve_expr::{LocalConstraintSolver, expr_key};
use super::traits::Obligation;
use super::{InferArg, InferConst, InferCx, InferSubst, InferTy, InferTyId};

/// The ADT a path pattern names and the fields its sub-patterns match.
pub(super) struct PatAdt {
    pub(super) ty: InferTyId,
    fields: PatAdtFields,
}

enum PatAdtFields {
    Concrete(Vec<StructFieldInfo>),
    Generic {
        kind: StructKind,
        mod_id: usize,
        subst: InferSubst,
    },
}

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    pub(super) fn bind_pat_into_env(
        &mut self,
        pat: &Pat,
        ty: InferTyId,
        env: &mut BTreeMap<String, InferTyId>,
    ) {
        self.bind_pat_with_mode(pat, ty, None, env);
    }

    /// Strips the references a non-reference pattern looks through and returns the
    /// default binding mode they leave: `Some(mutable)` binds by reference.
    fn peel_pat_refs(&mut self, ty: InferTyId, mode: Option<bool>) -> (InferTyId, Option<bool>) {
        let mut cur = self.cx.resolve_shallow(ty);
        let mut mode = mode;
        loop {
            let (mutable, inner) = match *self.cx.node(cur) {
                InferTy::Ref { mutable, inner } => (mutable, inner),
                InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                    TypeKind::Ref { mutable, inner } => (mutable, self.cx.concrete(inner)),
                    _ => return (cur, mode),
                },
                _ => return (cur, mode),
            };
            mode = Some(mode.unwrap_or(true) && mutable);
            cur = self.cx.resolve_shallow(inner);
        }
    }

    /// A template's type with a fresh inference variable for each parameter.
    fn fresh_adt(
        &mut self,
        gid: GenericTypeId,
        generics: &[GenericParam],
    ) -> (InferTyId, InferSubst) {
        let args: Vec<_> = generics
            .iter()
            .map(|gp| match gp {
                GenericParam::Type(_) => InferArg::Type(self.cx.fresh_ty_var()),
                GenericParam::Const(_) => InferArg::Const(self.cx.fresh_const_var()),
            })
            .collect();
        let subst = InferSubst::of_params(generics, &args);
        (self.cx.alloc(InferTy::Adt { gid, args }), subst)
    }

    pub(super) fn resolve_pat_adt(&mut self, path: &[String]) -> Option<PatAdt> {
        let (mod_id, self_ty) = (self.bc.mod_id, self.bc.self_ty);
        if let Some((ety, vidx)) = self
            .bc
            .sema
            .resolve_enum_variant_path_or_assoc(path, mod_id, self_ty)
        {
            let TypeKind::Enum(et) = self.bc.sema.types.get(ety) else {
                return None;
            };
            let fields = PatAdtFields::Concrete(et.variants.get(vidx)?.fields.clone());
            let ty = self.cx.concrete(ety);
            return Some(PatAdt { ty, fields });
        }
        let variant = self.bc.sema.resolve_generic_enum_variant_path(path, mod_id);
        if variant.is_none()
            && let Some(sty) = self.bc.sema.resolve_type_path(path, mod_id, self_ty)
        {
            let TypeKind::Struct(st) = self.bc.sema.types.get(sty) else {
                return None;
            };
            let fields = PatAdtFields::Concrete(st.fields.clone());
            let ty = self.cx.concrete(sty);
            return Some(PatAdt { ty, fields });
        }
        let raw_gid = match variant {
            Some((gid, _)) => gid,
            None => self.bc.sema.resolve_generic_type_path(path, mod_id)?,
        };
        let gid = self.bc.sema.unwrap_generic_type_alias(raw_gid);
        let tpl = &self.bc.sema.generic_types[gid.0 as usize];
        let kind = match (&tpl.kind, variant) {
            (GenericTypeKind::Enum(ed), Some((_, vidx))) => ed.variants.get(vidx)?.kind.clone(),
            (GenericTypeKind::Struct(sd), None) => sd.kind.clone(),
            _ => return None,
        };
        let (mod_id, generics) = (tpl.mod_id, tpl.generics.clone());
        let (ty, subst) = self.fresh_adt(gid, &generics);
        let fields = PatAdtFields::Generic {
            kind,
            mod_id,
            subst,
        };
        Some(PatAdt { ty, fields })
    }

    fn concrete_struct_adt(&self, ty: InferTyId) -> Option<PatAdt> {
        let InferTy::Concrete(ct) = *self.cx.node(ty) else {
            return None;
        };
        let TypeKind::Struct(st) = self.bc.sema.types.get(ct) else {
            return None;
        };
        let fields = PatAdtFields::Concrete(st.fields.clone());
        Some(PatAdt { ty, fields })
    }

    pub(super) fn pat_field_ty(
        &mut self,
        adt: &PatAdt,
        by_name: Option<&str>,
        idx: usize,
    ) -> Option<InferTyId> {
        let (te, mod_id, subst) = match &adt.fields {
            PatAdtFields::Concrete(fs) => {
                let f = match by_name {
                    Some(n) => fs.iter().find(|f| f.name == n),
                    None => fs.get(idx),
                }?;
                return Some(self.cx.concrete(f.ty));
            }
            PatAdtFields::Generic {
                kind,
                mod_id,
                subst,
            } => {
                let te = match (kind, by_name) {
                    (StructKind::Named(fs), Some(n)) => &fs.iter().find(|f| f.name == n)?.ty,
                    (StructKind::Tuple(fs), None) => &fs.get(idx)?.ty,
                    (StructKind::Tuple(fs), Some(n)) => &fs.get(n.parse::<usize>().ok()?)?.ty,
                    _ => return None,
                };
                (te, *mod_id, subst)
            }
        };
        Some(
            self.cx
                .lower_type_expr(self.bc.sema, te, mod_id, Some(adt.ty), subst),
        )
    }

    pub(super) fn pat_adt_arity(adt: &PatAdt) -> usize {
        match &adt.fields {
            PatAdtFields::Concrete(fs) => fs.len(),
            PatAdtFields::Generic { kind, .. } => match kind {
                StructKind::Unit => 0,
                StructKind::Tuple(fs) => fs.len(),
                StructKind::Named(fs) => fs.len(),
            },
        }
    }

    /// The field index of sub-pattern `i` of `n` when a `..` stands at `rest_pos`.
    fn rest_field_index(i: usize, n: usize, rest_pos: Option<usize>, arity: usize) -> usize {
        match rest_pos {
            Some(r) if i >= r => (arity + i).saturating_sub(n),
            _ => i,
        }
    }

    /// Constrains `ty` by a path pattern. A constant is compared at its own type; a
    /// unit struct or variant is matched through references.
    fn constrain_path_pat(&mut self, path: &[String], ty: InferTyId) -> bool {
        let (mod_id, self_ty) = (self.bc.mod_id, self.bc.self_ty);
        if let Some(adt) = self.resolve_pat_adt(path) {
            if Self::pat_adt_arity(&adt) != 0 {
                return false;
            }
            let (inner, _) = self.peel_pat_refs(ty, None);
            let _ = self.cx.unify(self.bc.sema, inner, adt.ty);
            return true;
        }
        if let Some((_, cty)) = self.bc.sema.resolve_const_path(path, mod_id, self_ty) {
            let cid = self.cx.concrete(cty);
            let _ = self.cx.unify(self.bc.sema, ty, cid);
            return true;
        }
        false
    }

    fn lit_pat_ty(&mut self, lit: &LitPat) -> InferTyId {
        match lit {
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
        }
    }

    fn range_bound_ty(&mut self, bound: &Expr) -> Option<InferTyId> {
        match &bound.kind {
            ExprKind::IntLit { suffix: None, .. } => Some(self.cx.fresh_int_var()),
            ExprKind::FloatLit(fl) if fl.suffix.is_none() => Some(self.cx.fresh_float_var()),
            ExprKind::Unary {
                op: UnaryOp::Neg,
                expr,
            } => self.range_bound_ty(expr),
            _ => {
                let t = self.bc.quick_infer_expr_ty(bound)?;
                Some(self.cx.concrete(t))
            }
        }
    }

    /// The elements of a tuple type, when `ty` is known to be one.
    pub(super) fn tuple_elem_tys(&mut self, ty: InferTyId) -> Option<Vec<InferTyId>> {
        match self.cx.node(ty) {
            InferTy::Tuple(es) => Some(es.clone()),
            InferTy::Concrete(ct) => match self.bc.sema.types.get(*ct) {
                TypeKind::Tuple(tt) => {
                    let elems = tt.elems.clone();
                    Some(elems.into_iter().map(|e| self.cx.concrete(e)).collect())
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Binds a slice pattern's elements and its named rest, which has the type of the
    /// remaining sub-slice or sub-array.
    fn bind_slice_pat(
        &mut self,
        sp: &SlicePat,
        ty: InferTyId,
        mode: Option<bool>,
        env: &mut BTreeMap<String, InferTyId>,
    ) {
        let fixed = sp.prefix.len() + sp.suffix.len();
        let known = match *self.cx.node(ty) {
            InferTy::Slice(elem) => Some((elem, None)),
            InferTy::Array { elem, len } => Some((elem, Some(len))),
            InferTy::Concrete(ct) => match *self.bc.sema.types.get(ct) {
                TypeKind::Slice(e) => Some((self.cx.concrete(e), None)),
                TypeKind::Array { elem, len } => Some((
                    self.cx.concrete(elem),
                    Some(InferConst::Concrete(i128::from(len))),
                )),
                _ => None,
            },
            _ => None,
        };
        let (elem, len) = known.unwrap_or_else(|| {
            let elem = self.cx.fresh_ty_var();
            if sp.rest.is_none() {
                let len = InferConst::Concrete(fixed as i128);
                let arr = self.cx.alloc(InferTy::Array { elem, len });
                let _ = self.cx.unify(self.bc.sema, ty, arr);
            }
            (elem, None)
        });
        if sp.rest.is_none()
            && let Some(len) = len
        {
            let _ = self
                .cx
                .unify_const(len, InferConst::Concrete(fixed as i128));
        }
        for p in sp.prefix.iter().chain(sp.suffix.iter()) {
            self.bind_pat_with_mode(p, elem, mode, env);
        }
        if let Some(Some(name)) = &sp.rest {
            let rest = match len.map(|l| self.cx.resolve_const(l)) {
                Some(InferConst::Concrete(n)) => self.cx.alloc(InferTy::Array {
                    elem,
                    len: InferConst::Concrete(n - fixed as i128),
                }),
                Some(InferConst::Var(_)) => {
                    let len = self.cx.fresh_const_var();
                    self.cx.alloc(InferTy::Array { elem, len })
                }
                None => self.cx.alloc(InferTy::Slice(elem)),
            };
            let bound = self.binding_ty(rest, mode);
            env.insert(name.clone(), bound);
        }
    }

    fn binding_ty(&mut self, ty: InferTyId, mode: Option<bool>) -> InferTyId {
        match mode {
            Some(mutable) => self.cx.alloc(InferTy::Ref { mutable, inner: ty }),
            None => ty,
        }
    }

    /// Constrains `ty` by `pat` and binds the pattern's variables in `env`, under the
    /// default binding modes (Reference, "Binding modes").
    pub(super) fn bind_pat_with_mode(
        &mut self,
        pat: &Pat,
        ty: InferTyId,
        default_mode: Option<bool>,
        env: &mut BTreeMap<String, InferTyId>,
    ) {
        match &pat.kind {
            PatKind::Wildcard | PatKind::QualifiedPath(_) => {}
            PatKind::Ident {
                name,
                is_mut,
                by_ref,
                subpat,
            } => {
                if subpat.is_none()
                    && !by_ref
                    && !is_mut
                    && self.constrain_path_pat(core::slice::from_ref(name), ty)
                {
                    return;
                }
                let mode = if *by_ref { Some(*is_mut) } else { default_mode };
                let bound = self.binding_ty(ty, mode);
                env.insert(name.clone(), bound);
                if let Some(sp) = subpat {
                    self.bind_pat_with_mode(sp, ty, default_mode, env);
                }
            }
            PatKind::Path(path) => {
                self.constrain_path_pat(path, ty);
            }
            PatKind::Tuple { elems, rest_pos } => {
                let (inner, mode) = self.peel_pat_refs(ty, default_mode);
                let tys = match self.tuple_elem_tys(inner) {
                    Some(tys) => tys,
                    None if rest_pos.is_none() => {
                        let vars: Vec<_> = elems.iter().map(|_| self.cx.fresh_ty_var()).collect();
                        let tup = if vars.is_empty() {
                            self.cx.concrete(TY_UNIT)
                        } else {
                            self.cx.alloc(InferTy::Tuple(vars.clone()))
                        };
                        let _ = self.cx.unify(self.bc.sema, inner, tup);
                        vars
                    }
                    None => Vec::new(),
                };
                let rest = rest_pos.map(|r| r as usize);
                for (i, p) in elems.iter().enumerate() {
                    let idx = Self::rest_field_index(i, elems.len(), rest, tys.len());
                    let et = match tys.get(idx) {
                        Some(&et) => et,
                        None => self.cx.fresh_ty_var(),
                    };
                    self.bind_pat_with_mode(p, et, mode, env);
                }
            }
            PatKind::Or(alts) => {
                for (i, alt) in alts.iter().enumerate() {
                    if i == 0 {
                        self.bind_pat_with_mode(alt, ty, default_mode, env);
                        continue;
                    }
                    // Every alternative binds the same names at the same types.
                    let mut alt_env = BTreeMap::new();
                    self.bind_pat_with_mode(alt, ty, default_mode, &mut alt_env);
                    for (name, t) in alt_env {
                        if let Some(&first) = env.get(&name) {
                            let _ = self.cx.unify(self.bc.sema, first, t);
                        }
                    }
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
                let (inner, mode) = self.peel_pat_refs(ty, default_mode);
                self.bind_slice_pat(sp, inner, mode, env);
            }
            PatKind::TupleStruct(ts) => {
                let (inner, mode) = self.peel_pat_refs(ty, default_mode);
                let Some(adt) = self.resolve_pat_adt(&ts.path) else {
                    return;
                };
                let _ = self.cx.unify(self.bc.sema, inner, adt.ty);
                let arity = Self::pat_adt_arity(&adt);
                for (i, p) in ts.elems.iter().enumerate() {
                    let idx = Self::rest_field_index(i, ts.elems.len(), ts.rest_pos, arity);
                    if let Some(ft) = self.pat_field_ty(&adt, None, idx) {
                        self.bind_pat_with_mode(p, ft, mode, env);
                    }
                }
            }
            PatKind::Struct(sp) => {
                let (inner, mode) = self.peel_pat_refs(ty, default_mode);
                let Some(adt) = self
                    .resolve_pat_adt(&sp.path)
                    .or_else(|| self.concrete_struct_adt(inner))
                else {
                    return;
                };
                let _ = self.cx.unify(self.bc.sema, inner, adt.ty);
                for fp in &sp.fields {
                    if let Some(ft) = self.pat_field_ty(&adt, Some(&fp.name), 0) {
                        self.bind_pat_with_mode(&fp.pat, ft, mode, env);
                    }
                }
            }
            PatKind::Lit(lit) => {
                let lt = self.lit_pat_ty(lit);
                // String and byte-string literals are references and match as such.
                let is_ref_lit = matches!(lit.as_ref(), LitPat::Str(_) | LitPat::ByteStr(_));
                let target = if is_ref_lit {
                    ty
                } else {
                    self.peel_pat_refs(ty, default_mode).0
                };
                let _ = self.cx.unify(self.bc.sema, target, lt);
            }
            PatKind::Range { lo, hi, .. } => {
                let (inner, _) = self.peel_pat_refs(ty, default_mode);
                for bound in [lo, hi].into_iter().flatten() {
                    if let Some(bt) = self.range_bound_ty(bound) {
                        let _ = self.cx.unify(self.bc.sema, inner, bt);
                    }
                }
            }
        }
    }

    pub(super) fn collect_expr_constraints(
        &mut self,
        expr: &'a Expr,
        env: &mut BTreeMap<String, InferTyId>,
        tracked: &BTreeSet<String>,
        depth: u32,
    ) {
        if depth > 48 || self.budget == 0 {
            return;
        }
        match &expr.kind {
            ExprKind::Call { args, .. } => {
                let _ = self.lower_value_expr(expr, env);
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
                self.collect_expr_constraints(&ae.lhs, env, tracked, depth + 1);
                self.collect_expr_constraints(&ae.rhs, env, tracked, depth + 1);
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
                let mut elem_ty = match self.cx.node(iter_res).clone() {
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
                    _ => None,
                };
                if elem_ty.is_none() {
                    let mut solved_item = None;
                    if let Some(it_tid) = self.bc.sema.core_trait_id("iter", "Iterator") {
                        let snap = self.cx.snapshot();
                        let item_v = self.cx.fresh_ty_var();
                        self.cx.register(Obligation::Projection {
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
                        self.cx.register(Obligation::Projection {
                            target: item_v,
                            self_ty: iter_ty,
                            trait_id: Some(ii_tid),
                            trait_args: Vec::new(),
                            assoc: String::from("Item"),
                        });
                        self.cx.solve_obligations(self.bc.sema);
                        solved_item = Some(self.cx.resolve_shallow(item_v));
                    }
                    elem_ty = solved_item;
                }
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
            ExprKind::Async(ae) => {
                let mut aenv = env.clone();
                let mut atracked = tracked.clone();
                self.collect_stmt_constraints(
                    &ae.body.stmts,
                    ae.body.tail.as_deref(),
                    None,
                    &mut aenv,
                    &mut atracked,
                    depth + 1,
                );
            }
            _ => {}
        }
    }

    pub(super) fn collect_stmt_constraints(
        &mut self,
        stmts: &'a [Stmt],
        tail: Option<&'a Expr>,
        block_expected: Option<TypeId>,
        env: &mut BTreeMap<String, InferTyId>,
        tracked: &mut BTreeSet<String>,
        depth: u32,
    ) {
        if depth > 48 || self.budget == 0 {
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
                        self.cx.solve_obligations(self.bc.sema);
                        self.drain_ready_closures();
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

    pub(super) fn infer_closure_param_pat_ty(&mut self, pat: &Pat) -> Option<InferTyId> {
        match &pat.kind {
            PatKind::Ref { mutable, inner } => {
                let inner_ty = self.infer_closure_param_pat_ty(inner)?;
                Some(self.cx.alloc(InferTy::Ref {
                    mutable: *mutable,
                    inner: inner_ty,
                }))
            }
            PatKind::Path(segs) => self
                .bc
                .sema
                .resolve_type_path(segs, self.bc.mod_id, self.bc.self_ty)
                .map(|t| self.cx.concrete(t)),
            PatKind::Ident {
                name, subpat: None, ..
            } => {
                let segs = [name.clone()];
                self.bc
                    .sema
                    .resolve_type_path(&segs, self.bc.mod_id, self.bc.self_ty)
                    .filter(|&st| {
                        matches!(self.bc.sema.types.get(st), TypeKind::Struct(sd) if sd.fields.is_empty())
                    })
                    .map(|t| self.cx.concrete(t))
            }
            PatKind::Struct(sp) => {
                if !sp.ty_args.is_empty() {
                    let te = TypeExpr {
                        kind: TypeExprKind::Path {
                            segs: sp.path.clone(),
                            args: sp.ty_args.clone().into(),
                        },
                        span: pat.span,
                    };
                    let cur_self = self.bc.self_ty.map(|st| self.cx.concrete(st));
                    Some(self.cx.lower_type_expr(
                        self.bc.sema,
                        &te,
                        self.bc.mod_id,
                        cur_self,
                        &InferSubst::default(),
                    ))
                } else {
                    self.bc
                        .sema
                        .resolve_type_path(&sp.path, self.bc.mod_id, self.bc.self_ty)
                        .map(|t| self.cx.concrete(t))
                }
            }
            PatKind::TupleStruct(ts) => self
                .bc
                .sema
                .resolve_type_path(&ts.path, self.bc.mod_id, self.bc.self_ty)
                .map(|t| self.cx.concrete(t)),
            PatKind::Tuple {
                elems,
                rest_pos: None,
            } if elems.is_empty() => Some(self.cx.concrete(TY_UNIT)),
            _ => None,
        }
    }

    pub(super) fn coerce_infer_lub(&mut self, a: InferTyId, b: InferTyId) -> Option<InferTyId> {
        let a_res = self.cx.resolve_shallow(a);
        let b_res = self.cx.resolve_shallow(b);
        let unpack_ref = |cx: &mut InferCx,
                          sema: &crate::rust::sema::Sema,
                          id: InferTyId|
         -> Option<(bool, InferTyId)> {
            match cx.node(id).clone() {
                InferTy::Ref { mutable, inner } => Some((mutable, cx.resolve_shallow(inner))),
                InferTy::Concrete(ct) => match *sema.types.get(ct) {
                    TypeKind::Ref { mutable, inner } => Some((mutable, cx.concrete(inner))),
                    _ => None,
                },
                _ => None,
            }
        };
        let slice_elem = |cx: &mut InferCx,
                          sema: &crate::rust::sema::Sema,
                          id: InferTyId|
         -> Option<InferTyId> {
            match cx.node(id).clone() {
                InferTy::Slice(el) | InferTy::Array { elem: el, .. } => Some(el),
                InferTy::Concrete(ct) => match *sema.types.get(ct) {
                    TypeKind::Slice(el) | TypeKind::Array { elem: el, .. } => Some(cx.concrete(el)),
                    _ => None,
                },
                _ => None,
            }
        };
        if let (Some((m1, i1)), Some((m2, i2))) = (
            unpack_ref(&mut self.cx, self.bc.sema, a_res),
            unpack_ref(&mut self.cx, self.bc.sema, b_res),
        ) {
            let shared_mut = m1 && m2;
            let snap = self.cx.snapshot_light();
            if self.cx.unify(self.bc.sema, i1, i2).is_ok() {
                return Some(self.cx.alloc(InferTy::Ref {
                    mutable: shared_mut,
                    inner: i1,
                }));
            }
            self.cx.rollback_light(snap);
            if let (Some(e1), Some(e2)) = (
                slice_elem(&mut self.cx, self.bc.sema, i1),
                slice_elem(&mut self.cx, self.bc.sema, i2),
            ) {
                let snap2 = self.cx.snapshot_light();
                if self.cx.unify(self.bc.sema, e1, e2).is_ok() {
                    let sl = self.cx.alloc(InferTy::Slice(e1));
                    return Some(self.cx.alloc(InferTy::Ref {
                        mutable: shared_mut,
                        inner: sl,
                    }));
                }
                self.cx.rollback_light(snap2);
            }
        }
        let unpack_ptr = |cx: &mut InferCx,
                          sema: &crate::rust::sema::Sema,
                          id: InferTyId|
         -> Option<(bool, InferTyId)> {
            match cx.node(id).clone() {
                InferTy::Ptr { mutable, inner } => Some((mutable, cx.resolve_shallow(inner))),
                InferTy::Concrete(ct) => match *sema.types.get(ct) {
                    TypeKind::Ptr { mutable, inner } => Some((mutable, cx.concrete(inner))),
                    _ => None,
                },
                _ => None,
            }
        };
        if let (Some((m1, i1)), Some((m2, i2))) = (
            unpack_ptr(&mut self.cx, self.bc.sema, a_res),
            unpack_ptr(&mut self.cx, self.bc.sema, b_res),
        ) {
            let snap = self.cx.snapshot_light();
            if self.cx.unify(self.bc.sema, i1, i2).is_ok() {
                return Some(self.cx.alloc(InferTy::Ptr {
                    mutable: m1 && m2,
                    inner: i1,
                }));
            }
            self.cx.rollback_light(snap);
        }
        if let (Some(c1), Some(c2)) = (
            self.cx
                .materialize(self.bc.sema, a_res, crate::rust::span::Span::DUMMY),
            self.cx
                .materialize(self.bc.sema, b_res, crate::rust::span::Span::DUMMY),
        ) && let Some(lub) = self.bc.unify_ref_deref_branch(c1, c2)
        {
            return Some(self.cx.concrete(lub));
        }
        None
    }
}

/// Unifies all non-diverging match arms in `InferCx` to infer the common result
/// type of a `match` expression whose earlier arms leave type parameters open
/// (e.g. `HeaderValuesIter::One(None)` combined with `HeaderValuesIter::Many(iter)`).
pub(in crate::rust::sema) fn solve_match_arms_ty(
    bc: &mut super::super::body::BodyChecker<'_>,
    scrut_ty: TypeId,
    arms: &[MatchArm],
    span: crate::rust::span::Span,
) -> Option<TypeId> {
    let mut solver = LocalConstraintSolver::new(bc);
    let sty = solver.cx.concrete(scrut_ty);
    let mut out = solver.cx.fresh_ty_var();
    let mut saw_non_never = false;
    for arm in arms {
        let mut arm_env = BTreeMap::new();
        solver.bind_pat_into_env(&arm.pat, sty, &mut arm_env);
        let bty = solver.lower_value_expr(&arm.body, &arm_env);
        let b_res = solver.cx.resolve_shallow(bty);
        if matches!(solver.cx.node(b_res), InferTy::Concrete(t) if *t == TY_NEVER) {
            continue;
        }
        saw_non_never = true;
        let snap = solver.cx.snapshot_light();
        if solver.cx.unify(solver.bc.sema, out, bty).is_err() {
            solver.cx.rollback_light(snap);
            if let Some(lub) = solver.coerce_infer_lub(out, bty) {
                out = lub;
            }
        }
    }
    if !saw_non_never {
        return None;
    }
    solver.solve_worklist();
    if solver.had_conflict {
        return None;
    }
    solver
        .cx
        .materialize_final(solver.bc.sema, out, span)
        .filter(|&ct| ct != TY_NEVER && !solver.bc.sema.types.is_unsized(ct))
}
