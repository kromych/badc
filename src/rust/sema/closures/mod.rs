//! Closure capture analysis, anonymous environment struct synthesis,
//! synthetic closure function generation, and closure call lowering.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::FnSig;
use super::body::BodyChecker;
use super::generics::{ClosureInfo, SubstEnv, TraitId};

mod capture;
use capture::*;
pub(super) use capture::{
    collect_field_capture_uses, collect_pat_bindings, field_name_key, patch_provisional_try_block,
    patch_provisional_try_returns,
};

#[derive(Debug, Clone)]
pub(super) struct CapturedVar {
    pub field_idx: usize,
    pub field_offset: u64,
    pub inner_ty: TypeId,
    pub by_ref: bool,
    pub ref_mut: bool,
    pub is_mut_binding: bool,
}

#[derive(Debug, Clone)]
pub(super) struct AsyncFieldCap {
    pub local: LocalId,
    pub inner_ty: TypeId,
    pub by_ref: bool,
    pub ref_mut: bool,
    pub is_mut_binding: bool,
}

#[derive(Debug, Clone)]
pub(super) enum CapSource {
    WholeVar,
    VarField(String, usize, u64),
    OuterField(String),
}

#[derive(Debug, Clone)]
pub(super) struct CapturedEnv {
    pub env_local: LocalId,
    pub env_ty: TypeId,
    pub env_by_val: bool,
    pub vars: BTreeMap<String, CapturedVar>,
    pub field_vars: BTreeMap<(String, String), CapturedVar>,
}

impl<'a> BodyChecker<'a> {
    pub(super) fn has_capturable_var(&self, name: &str) -> bool {
        self.lookup_local(name).is_some()
            || self.async_ref_captures.contains_key(name)
            || self
                .captured_env
                .as_ref()
                .is_some_and(|ce| ce.vars.contains_key(name))
    }

    pub(super) fn is_capturable_var_mut(&self, name: &str) -> bool {
        if let Some((lid, _)) = self.lookup_local(name) {
            return self.locals[lid.0 as usize].is_mut;
        }
        if let Some(&(_, _, is_mut)) = self.async_ref_captures.get(name) {
            return is_mut;
        }
        if let Some(ce) = &self.captured_env
            && let Some(cv) = ce.vars.get(name)
        {
            return !cv.by_ref || cv.ref_mut;
        }
        false
    }

    pub(super) fn capturable_var_ty(&self, name: &str) -> Option<TypeId> {
        if let Some((_, ty)) = self.lookup_local(name) {
            return Some(ty);
        }
        if let Some(&(_, inner_ty, _)) = self.async_ref_captures.get(name) {
            return Some(inner_ty);
        }
        self.captured_env
            .as_ref()
            .and_then(|ce| ce.vars.get(name))
            .map(|cv| cv.inner_ty)
    }

    pub(super) fn capturable_field_info(
        &self,
        var: &str,
        field: &str,
    ) -> Option<(TypeId, bool, bool, bool)> {
        let key = (String::from(var), String::from(field));
        if let Some(fc) = self.async_field_captures.get(&key) {
            return Some((fc.inner_ty, fc.by_ref, fc.ref_mut, fc.is_mut_binding));
        }
        self.captured_env
            .as_ref()
            .and_then(|ce| ce.field_vars.get(&key))
            .map(|cv| (cv.inner_ty, cv.by_ref, cv.ref_mut, cv.is_mut_binding))
    }

    pub(super) fn capturable_field_ty(&self, var: &str, field: &str) -> Option<TypeId> {
        self.capturable_field_info(var, field).map(|(ty, ..)| ty)
    }

    pub(super) fn has_capturable_field(&self, var: &str, field: &str) -> bool {
        self.capturable_field_info(var, field).is_some()
    }

    pub(super) fn is_capturable_field_mut(&self, var: &str, field: &str) -> bool {
        self.capturable_field_info(var, field)
            .is_some_and(|(_, by_ref, ref_mut, is_mut)| is_mut && (!by_ref || ref_mut))
    }

    pub(super) fn emit_cap_source_access(
        &mut self,
        var_name: &str,
        src: &CapSource,
        inner_ty: TypeId,
        span: Span,
    ) -> Option<HirExpr> {
        match src {
            CapSource::WholeVar => self.emit_var_access(var_name, span),
            CapSource::VarField(_, fi_idx, fi_off) => {
                let base_access = self.emit_var_access(var_name, span)?;
                Some(HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(base_access),
                        field_idx: *fi_idx,
                        offset: *fi_off,
                        is_packed: false,
                    },
                    ty: inner_ty,
                    span,
                })
            }
            CapSource::OuterField(fname) => self.emit_captured_field_access(var_name, fname, span),
        }
    }

    /// Lower a reference to an outer local or captured environment variable as an HIR lvalue.
    pub(super) fn emit_var_access(&mut self, name: &str, span: Span) -> Option<HirExpr> {
        if let Some((lid, ty)) = self.lookup_local(name) {
            return Some(HirExpr {
                kind: HirExprKind::Local(lid),
                ty,
                span,
            });
        }
        if let Some(&(lid, inner_ty, is_mut)) = self.async_ref_captures.get(name) {
            let ref_ty = self.sema.types.intern_ref(is_mut, inner_ty);
            return Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Local(lid),
                        ty: ref_ty,
                        span,
                    }),
                },
                ty: inner_ty,
                span,
            });
        }
        let (env_local, env_ty, env_by_val, cv) = {
            let ce = self.captured_env.as_ref()?;
            let cv = ce.vars.get(name)?.clone();
            (ce.env_local, ce.env_ty, ce.env_by_val, cv)
        };
        let env_base = if env_by_val {
            HirExpr {
                kind: HirExprKind::Local(env_local),
                ty: env_ty,
                span,
            }
        } else {
            let env_ptr_ty = self.sema.types.intern_ref(true, env_ty);
            HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Local(env_local),
                        ty: env_ptr_ty,
                        span,
                    }),
                },
                ty: env_ty,
                span,
            }
        };
        let field_ty = if cv.by_ref {
            self.sema.types.intern_ref(cv.ref_mut, cv.inner_ty)
        } else {
            cv.inner_ty
        };
        let field_expr = HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(env_base),
                field_idx: cv.field_idx,
                offset: cv.field_offset,
                is_packed: false,
            },
            ty: field_ty,
            span,
        };
        if cv.by_ref {
            Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(field_expr),
                },
                ty: cv.inner_ty,
                span,
            })
        } else {
            Some(field_expr)
        }
    }

    pub(super) fn emit_captured_field_access(
        &mut self,
        var: &str,
        field_name: &str,
        span: Span,
    ) -> Option<HirExpr> {
        let key = (String::from(var), String::from(field_name));
        if let Some(fc) = self.async_field_captures.get(&key).cloned() {
            if fc.by_ref {
                let ref_ty = self
                    .sema
                    .types
                    .intern_ref(fc.ref_mut && fc.is_mut_binding, fc.inner_ty);
                return Some(HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(HirExpr {
                            kind: HirExprKind::Local(fc.local),
                            ty: ref_ty,
                            span,
                        }),
                    },
                    ty: fc.inner_ty,
                    span,
                });
            }
            return Some(HirExpr {
                kind: HirExprKind::Local(fc.local),
                ty: fc.inner_ty,
                span,
            });
        }
        let (env_local, env_ty, env_by_val, cv) = {
            let ce = self.captured_env.as_ref()?;
            let cv = ce.field_vars.get(&key)?.clone();
            (ce.env_local, ce.env_ty, ce.env_by_val, cv)
        };
        let env_base = if env_by_val {
            HirExpr {
                kind: HirExprKind::Local(env_local),
                ty: env_ty,
                span,
            }
        } else {
            let env_ptr_ty = self.sema.types.intern_ref(true, env_ty);
            HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Local(env_local),
                        ty: env_ptr_ty,
                        span,
                    }),
                },
                ty: env_ty,
                span,
            }
        };
        let field_ty = if cv.by_ref {
            self.sema.types.intern_ref(cv.ref_mut, cv.inner_ty)
        } else {
            cv.inner_ty
        };
        let field_expr = HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(env_base),
                field_idx: cv.field_idx,
                offset: cv.field_offset,
                is_packed: false,
            },
            ty: field_ty,
            span,
        };
        if cv.by_ref {
            Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(field_expr),
                },
                ty: cv.inner_ty,
                span,
            })
        } else {
            Some(field_expr)
        }
    }

    /// Type-check and lower a closure literal (`[move] |params| [-> ret] body`).
    pub(super) fn check_closure_expr(
        &mut self,
        is_move: bool,
        params: &[ClosureParam],
        ret: Option<&TypeExpr>,
        body: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // 1. Determine expected parameter and return types from:
        //    (a) explicit `expected: fn(P...) -> R`, or
        //    (b) `self.expected_closure_sig` (from generic `Fn(...)` bound or RPIT return).
        let mut consumed_rpit_inner = false;
        let (exp_params, exp_ret): (Vec<TypeId>, Option<TypeId>) = if let Some(exp_ty) = expected
            && let TypeKind::FnPtr(fp) = self.sema.types.get(exp_ty).clone()
        {
            (fp.params, Some(fp.ret))
        } else if let Some(exp_ty) = expected
            && let TypeKind::DynTrait(dt) = self.sema.types.get(exp_ty).clone()
            && let Some((ps, r)) = dt.fn_sig
        {
            (ps, Some(r))
        } else if let Some(exp_ty) = expected
            && let TypeKind::Ref { inner, .. } = self.sema.types.get(exp_ty).clone()
            && let TypeKind::DynTrait(dt) = self.sema.types.get(inner).clone()
            && let Some((ps, r)) = dt.fn_sig
        {
            (ps, Some(r))
        } else if let Some(exp_ty) = expected
            && let TypeKind::DynTrait(dt) = self.sema.types.get(exp_ty).clone()
            && dt.fn_sig.is_none()
            && let Some((ps, r)) = {
                let tid = TraitId(dt.trait_id as u32);
                let mut found_sig: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                let imp_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&tid)
                    .cloned()
                    .unwrap_or_default();
                for idx in imp_idxs {
                    let (imp_mod, imp_gens, imp_target, imp_targs) = {
                        let imp = &self.sema.trait_impls[idx];
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            imp.block
                                .trait_path
                                .as_ref()
                                .map_or_else(Vec::new, |(_, a)| a.clone()),
                        )
                    };
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp_target.kind
                    else {
                        continue;
                    };
                    if tsegs.len() != 1 || !targs.is_empty() {
                        continue;
                    }
                    let pname = &tsegs[0];
                    let Some(fb) = imp_gens.iter().find_map(|gp| match gp {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref()
                                && name == pname =>
                        {
                            Some(fb.clone())
                        }
                        _ => None,
                    }) else {
                        continue;
                    };
                    if fb.params.len() != params.len() {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (ga, &dt_arg) in imp_targs.iter().zip(dt.type_args.iter()) {
                        if let GenericArg::Type(te) = ga {
                            self.sema.unify_type_expr(
                                te, dt_arg, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                            );
                        }
                    }
                    let subst = SubstEnv {
                        types: inf_t,
                        consts: inf_c,
                        ..SubstEnv::default()
                    };
                    self.sema.push_subst(subst);
                    let mut ps = Vec::with_capacity(fb.params.len());
                    let mut ok = true;
                    for pte in &fb.params {
                        if let Ok(pt) = self.sema.resolve_type(pte, imp_mod, None) {
                            ps.push(pt);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    let r_opt = if ok {
                        match &fb.ret {
                            Some(rte) => self.sema.resolve_type(rte, imp_mod, None).ok(),
                            None => Some(TY_UNIT),
                        }
                    } else {
                        None
                    };
                    self.sema.pop_subst();
                    if ok {
                        found_sig = Some((ps, r_opt));
                        break;
                    }
                }
                found_sig
            }
        {
            (ps, r)
        } else if let Some((ps, r)) = self.expected_closure_sig.clone() {
            (ps, r)
        } else if let Some((ps, r)) = self.rpit_inner_fn_sig.clone()
            && ps.len() == params.len()
        {
            consumed_rpit_inner = true;
            (ps, r)
        } else {
            (Vec::new(), None)
        };

        // 2. Resolve each closure parameter's concrete type.
        let mut param_tys = Vec::with_capacity(params.len());
        let mut wildcard_ref_param_mask = 0u64;
        let param_hint_mark = self.hint_env.len();
        for (i, cp) in params.iter().enumerate() {
            if let Some(te) = &cp.ty
                && !matches!(te.kind, TypeExprKind::Infer)
            {
                let pty_opt = if super::body::type_expr_has_infer(te) {
                    exp_params
                        .get(i)
                        .and_then(|&et| self.resolve_partial_type_expr(te, et).ok())
                } else {
                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                };
                if let Some(pty) = pty_opt {
                    self.push_pat_hint_bindings(&cp.pat, pty, "");
                }
            }
        }
        for (i, cp) in params.iter().enumerate() {
            let pty = if let Some(te) = &cp.ty
                && !matches!(te.kind, TypeExprKind::Infer)
            {
                if super::body::type_expr_has_infer(te) {
                    if let Some(&et) = exp_params.get(i) {
                        self.resolve_partial_type_expr(te, et)?
                    } else if let PatKind::Ident { name, .. } = &cp.pat.kind
                        && let Some(inferred) =
                            self.infer_partial_closure_param_from_body(name, te, body)
                    {
                        inferred
                    } else if let PatKind::Ident { name, .. } = &cp.pat.kind
                        && let Some(inferred) = self.scan_expr_for_var_hint(name, body)
                        && let Ok(resolved) = {
                            let eff_inf = if let TypeExprKind::Ref { mutable, .. } = &te.kind
                                && !matches!(self.sema.types.get(inferred), TypeKind::Ref { .. })
                            {
                                self.sema.types.intern_ref(*mutable, inferred)
                            } else {
                                inferred
                            };
                            self.resolve_partial_type_expr(te, eff_inf)
                        }
                    {
                        resolved
                    } else if i == 0
                        && let Some((nom_i, _)) = self.nom_parser_ie
                        && let TypeExprKind::Ref {
                            mutable: true,
                            inner,
                        } = &te.kind
                        && matches!(inner.kind, TypeExprKind::Infer)
                    {
                        self.sema.types.intern_ref(true, nom_i)
                    } else if matches!(cp.pat.kind, PatKind::Wildcard)
                        && let TypeExprKind::Ref { mutable, inner } = &te.kind
                        && matches!(inner.kind, TypeExprKind::Infer)
                    {
                        if i < 64 {
                            wildcard_ref_param_mask |= 1u64 << i;
                        }
                        self.sema.types.intern_ref(*mutable, TY_UNIT)
                    } else {
                        self.sema.resolve_type(te, self.mod_id, self.self_ty)?
                    }
                } else {
                    self.sema.resolve_type(te, self.mod_id, self.self_ty)?
                }
            } else if let Some(&et) = exp_params.get(i) {
                if self.expected_closure_sig.is_some()
                    && let PatKind::Ident { name, .. } = &cp.pat.kind
                    && let Some(body_hint) = self.scan_expr_for_var_hint(name, body)
                    && ((et == TY_I32 && self.sema.types.is_int(body_hint))
                        || (et == TY_F64 && self.sema.types.is_float(body_hint)))
                {
                    body_hint
                } else {
                    et
                }
            } else if let PatKind::Ident { name, .. } = &cp.pat.kind
                && let Some(inferred) = self.scan_expr_for_var_hint(name, body)
            {
                inferred
            } else if i == 0
                && params.len() == 1
                && let Some((nom_i, _)) = self.nom_parser_ie
                && let PatKind::Ident { name, .. } = &cp.pat.kind
                && super::body::ast_util::expr_mentions_ident(body, name)
            {
                nom_i
            } else if let PatKind::Ref { mutable, inner } = &cp.pat.kind
                && let PatKind::Ident {
                    name, subpat: None, ..
                } = &inner.kind
                && let Some(inferred) = self.scan_expr_for_var_hint(name, body)
            {
                self.sema.types.intern_ref(*mutable, inferred)
            } else if let PatKind::Struct(__sp) = &cp.pat.kind
                && let StructPat { path, ty_args, .. } = __sp.as_ref()
                && let Some(sty) = if !ty_args.is_empty() {
                    let te = TypeExpr {
                        kind: TypeExprKind::Path {
                            segs: path.clone(),
                            args: ty_args.clone().into(),
                        },
                        span: cp.span,
                    };
                    self.sema.resolve_type(&te, self.mod_id, self.self_ty).ok()
                } else {
                    self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                }
            {
                sty
            } else if matches!(
                &cp.pat.kind,
                PatKind::Tuple { elems, .. } if elems.is_empty()
            ) {
                TY_UNIT
            } else if let PatKind::Tuple {
                elems: pelems,
                rest_pos: None,
            } = &cp.pat.kind
                && !pelems.is_empty()
                && let Some(tup_ty) = {
                    let mut etys = Vec::with_capacity(pelems.len());
                    let mut ok = true;
                    for ep in pelems {
                        if let PatKind::Ident { name, .. } = &ep.kind
                            && let Some(et) = self.scan_expr_for_var_hint(name, body)
                        {
                            etys.push(et);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    ok.then(|| self.sema.types.intern_tuple(etys))
                }
            {
                tup_ty
            } else {
                self.hint_env.truncate(param_hint_mark);
                return Err(RustError::new(
                    Phase::Sema,
                    cp.span,
                    "type annotation needed for closure parameter",
                ));
            };
            self.push_pat_hint_bindings(&cp.pat, pty, "");
            param_tys.push(pty);
        }
        self.hint_env.truncate(param_hint_mark);

        let explicit_ret = match ret {
            Some(r) if !matches!(r.kind, TypeExprKind::Infer) => {
                if super::body::type_expr_has_infer(r) {
                    exp_ret
                } else {
                    Some(self.sema.resolve_type(r, self.mod_id, self.self_ty)?)
                }
            }
            _ => exp_ret,
        };

        // 3. Collect free outer variables referenced by the closure body.
        let mut bound: Vec<BTreeSet<String>> = vec![BTreeSet::new()];
        for cp in params {
            collect_pat_bindings(&cp.pat, bound.last_mut().unwrap());
        }
        let mut raw_captures: Vec<(String, u8)> = Vec::new();
        let mut cap_indices: BTreeMap<String, usize> = BTreeMap::new();
        let mut field_modes: BTreeMap<(String, String), u8> = BTreeMap::new();
        self.scan_value_expr_captures(
            body,
            &mut bound,
            &mut raw_captures,
            &mut cap_indices,
            &mut field_modes,
        );

        // 4. Synthesize the anonymous closure environment struct type.
        // RFC 2229 disjoint field captures: if a captured struct variable (without an explicit
        // `Drop` impl) is only accessed via direct named field projections (`f.mnemonic`,
        // `self.dep.file`), capture only those fields with each field's required capture mode.
        let mut whole_uses: BTreeSet<String> = BTreeSet::new();
        let mut field_uses: BTreeMap<String, Vec<String>> = BTreeMap::new();
        {
            let mut fbound: Vec<BTreeSet<String>> = vec![BTreeSet::new()];
            for cp in params {
                collect_pat_bindings(&cp.pat, fbound.last_mut().unwrap());
            }
            collect_field_capture_uses(body, &mut fbound, &mut whole_uses, &mut field_uses);
        }

        struct CapEntry {
            env_field: String,
            var_name: String,
            src: CapSource,
            inner_ty: TypeId,
            by_ref: bool,
            ref_mut: bool,
            is_mut_binding: bool,
        }

        let closure_num = self.sema.next_closure_id;
        self.sema.next_closure_id += 1;
        let env_name = format!("__closure_{closure_num}");
        let mut field_specs: Vec<(String, TypeId)> = Vec::with_capacity(raw_captures.len());
        let mut capture_entries: Vec<CapEntry> = Vec::with_capacity(raw_captures.len());
        let mut consumes_env = false;

        for (cname, cap_mode) in &raw_captures {
            let inner_ty = self.capturable_var_ty(cname).unwrap_or(TY_UNIT);
            if !whole_uses.contains(cname)
                && !self.sema.has_explicit_drop_impl(inner_ty)
                && let Some(fnames) = field_uses.get(cname)
                && !fnames.is_empty()
                && let TypeKind::Struct(st) = self.sema.types.get(inner_ty).clone()
                && st.repr.packed.is_none()
            {
                let mut resolved_fields = Vec::with_capacity(fnames.len());
                let mut all_ok = true;
                for fname in fnames {
                    if let Some((fi_idx, fi)) =
                        st.fields.iter().enumerate().find(|(_, f)| f.name == *fname)
                    {
                        resolved_fields.push((fname.clone(), fi_idx, fi.offset, fi.ty));
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    for (fname, fi_idx, fi_off, fi_ty) in resolved_fields {
                        let env_field = format!("__fcap_{}_{}", field_specs.len(), fname);
                        let fmode = field_modes
                            .get(&(cname.clone(), fname.clone()))
                            .copied()
                            .unwrap_or(0);
                        let f_consumed_drop = fmode == 2
                            && !matches!(self.sema.types.get(fi_ty), TypeKind::Ref { .. })
                            && self.sema.type_is_non_copy_for_capture(fi_ty);
                        if f_consumed_drop {
                            consumes_env = true;
                        }
                        let copy_ref = matches!(
                            self.sema.types.get(fi_ty),
                            TypeKind::Ref { mutable: false, .. }
                        ) || (fmode == 2
                            && matches!(
                                self.sema.types.get(fi_ty),
                                TypeKind::Ref { mutable: true, .. }
                            ));
                        let (by_ref, ref_mut, field_ty) = if is_move || f_consumed_drop || copy_ref
                        {
                            (false, false, fi_ty)
                        } else if fmode >= 1 {
                            let rty = self.sema.types.intern_ref(true, fi_ty);
                            (true, true, rty)
                        } else {
                            let rty = self.sema.types.intern_ref(false, fi_ty);
                            (true, false, rty)
                        };
                        let outer_is_mut = if let Some((lid, _)) = self.lookup_local(cname) {
                            self.locals[lid.0 as usize].is_mut
                        } else if let Some(&(_, _, is_mut)) = self.async_ref_captures.get(cname) {
                            is_mut
                        } else if let Some(ref env) = self.captured_env {
                            env.vars.get(cname).is_some_and(|cv| cv.is_mut_binding)
                        } else {
                            false
                        };
                        field_specs.push((env_field.clone(), field_ty));
                        capture_entries.push(CapEntry {
                            env_field,
                            var_name: cname.clone(),
                            src: CapSource::VarField(fname, fi_idx, fi_off),
                            inner_ty: fi_ty,
                            by_ref,
                            ref_mut,
                            is_mut_binding: outer_is_mut,
                        });
                    }
                    continue;
                }
            }
            let consumed_drop = *cap_mode == 2
                && !matches!(self.sema.types.get(inner_ty), TypeKind::Ref { .. })
                && self.sema.type_is_non_copy_for_capture(inner_ty);
            if consumed_drop {
                consumes_env = true;
            }
            let is_mut_binding = if let Some((lid, _)) = self.lookup_local(cname) {
                self.locals[lid.0 as usize].is_mut
            } else if let Some(&(_, _, is_mut)) = self.async_ref_captures.get(cname) {
                is_mut
            } else if let Some(ref env) = self.captured_env {
                env.vars.get(cname).is_some_and(|cv| cv.is_mut_binding)
            } else {
                false
            };
            // Capture immutable `&T` / non-`mut`-binding `&mut T` references by value
            // (reborrow copy) rather than taking the address of the local reference slot,
            // preventing dangling stack pointers in escaping closures (e.g. `-> impl Iterator`).
            let copy_ref =
                !is_mut_binding && matches!(self.sema.types.get(inner_ty), TypeKind::Ref { .. });
            let copy_closure =
                *cap_mode == 2 && !is_mut_binding && self.sema.closures.contains_key(&inner_ty);
            let must_move = is_move || consumed_drop || copy_ref || copy_closure;
            let (by_ref, ref_mut, field_ty) = if must_move {
                (false, false, inner_ty)
            } else {
                let rmut = *cap_mode >= 1;
                let rty = self.sema.types.intern_ref(rmut, inner_ty);
                (true, rmut, rty)
            };
            field_specs.push((cname.clone(), field_ty));
            capture_entries.push(CapEntry {
                env_field: cname.clone(),
                var_name: cname.clone(),
                src: CapSource::WholeVar,
                inner_ty,
                by_ref,
                ref_mut,
                is_mut_binding,
            });
        }
        for (cname, fnames) in &field_uses {
            if cap_indices.contains_key(cname) || self.lookup_local(cname).is_some() {
                continue;
            }
            for fname in fnames {
                let Some((fi_ty, _, _, outer_is_mut)) = self.capturable_field_info(cname, fname)
                else {
                    continue;
                };
                let env_field = format!("__fcap_{}_{}", field_specs.len(), fname);
                let fmode = field_modes
                    .get(&(cname.clone(), fname.clone()))
                    .copied()
                    .unwrap_or(0);
                let f_consumed_drop = fmode == 2
                    && !matches!(self.sema.types.get(fi_ty), TypeKind::Ref { .. })
                    && self.sema.type_is_non_copy_for_capture(fi_ty);
                if f_consumed_drop {
                    consumes_env = true;
                }
                let copy_ref = matches!(
                    self.sema.types.get(fi_ty),
                    TypeKind::Ref { mutable: false, .. }
                ) || (fmode == 2
                    && matches!(
                        self.sema.types.get(fi_ty),
                        TypeKind::Ref { mutable: true, .. }
                    ));
                let copy_closure =
                    fmode == 2 && !outer_is_mut && self.sema.closures.contains_key(&fi_ty);
                let (by_ref, ref_mut, field_ty) =
                    if is_move || f_consumed_drop || copy_ref || copy_closure {
                        (false, false, fi_ty)
                    } else if fmode >= 1 {
                        let rty = self.sema.types.intern_ref(true, fi_ty);
                        (true, true, rty)
                    } else {
                        let rty = self.sema.types.intern_ref(false, fi_ty);
                        (true, false, rty)
                    };
                field_specs.push((env_field.clone(), field_ty));
                capture_entries.push(CapEntry {
                    env_field,
                    var_name: cname.clone(),
                    src: CapSource::OuterField(fname.clone()),
                    inner_ty: fi_ty,
                    by_ref,
                    ref_mut,
                    is_mut_binding: outer_is_mut,
                });
            }
        }

        let recheck_key = (self.file, span, param_tys.clone(), field_specs.clone());
        if self.rechecking_deferred_block
            && let Some(&existing_env_ty) = self.deferred_recheck_closures.get(&recheck_key)
        {
            let mut init_fields = Vec::with_capacity(capture_entries.len());
            for (idx, cap) in capture_entries.iter().enumerate() {
                let access = self
                    .emit_cap_source_access(&cap.var_name, &cap.src, cap.inner_ty, span)
                    .expect("captured variable must exist");
                let val = if cap.by_ref {
                    let rty = self.sema.types.intern_ref(cap.ref_mut, access.ty);
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: if cap.ref_mut {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(access),
                        },
                        ty: rty,
                        span,
                    }
                } else {
                    access
                };
                init_fields.push((idx, val));
            }
            return Ok(HirExpr {
                kind: HirExprKind::StructInit {
                    fields: init_fields,
                },
                ty: existing_env_ty,
                span,
            });
        }

        let (sfields, ssize, salign) = self.sema.types.layout_fields(&field_specs, Repr::default());
        let env_ty = self
            .sema
            .types
            .push(TypeKind::Struct(alloc::rc::Rc::new(StructType {
                name: env_name.clone(),
                is_tuple: false,
                repr: Repr::default(),
                fields: sfields.clone(),
                size: ssize,
                align: salign,
            })));
        let env_ptr_ty = self.sema.types.intern_ref(true, env_ty);

        // 5. Build the closure body's `BodyChecker` and type-check the body.
        let is_non_capturing = capture_entries.is_empty();
        let mut cap_map = BTreeMap::new();
        let mut field_cap_map = BTreeMap::new();
        for (idx, cap) in capture_entries.iter().enumerate() {
            let cv = CapturedVar {
                field_idx: idx,
                field_offset: sfields[idx].offset,
                inner_ty: cap.inner_ty,
                by_ref: cap.by_ref,
                ref_mut: cap.ref_mut,
                is_mut_binding: cap.is_mut_binding,
            };
            match &cap.src {
                CapSource::VarField(fname, _, _) | CapSource::OuterField(fname) => {
                    field_cap_map.insert((cap.var_name.clone(), fname.clone()), cv);
                }
                CapSource::WholeVar => {
                    cap_map.insert(cap.var_name.clone(), cv);
                }
            }
        }

        let closure_partial_ret = if explicit_ret.is_none()
            && let Some(r) = ret
            && !matches!(r.kind, TypeExprKind::Infer)
            && super::body::type_expr_has_infer(r)
        {
            Some((self.mod_id, r.clone(), None))
        } else {
            self.expected_closure_partial_ret.clone()
        };
        let explicit_ret_is_unsized = explicit_ret.is_some_and(|rt| self.sema.types.is_unsized(rt));
        let inherited_try_err = if self.provisional_result_ok.is_some() {
            None
        } else {
            self.try_err_hint.or_else(|| {
                if !self.is_inferring_ret
                    && self.ret_ty != TY_UNIT
                    && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                {
                    et.variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                } else {
                    None
                }
            })
        };
        let tail_ok_err_ty = if explicit_ret.is_none() && self.provisional_result_err.is_none() {
            let mut tail = body;
            while let ExprKind::Block { block, .. } = &tail.kind {
                if let Some(t) = block.tail.as_deref() {
                    tail = t;
                } else {
                    break;
                }
            }
            if let ExprKind::Call { callee, args } = &tail.kind
                && args.len() == 1
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && segs.last().map(String::as_str) == Some("Ok")
                && __pa.ty_args().len() == 2
                && let GenericArg::Type(err_te) = &__pa.ty_args()[1]
                && !super::body::type_expr_has_infer(err_te)
            {
                self.sema
                    .resolve_type(err_te, self.mod_id, self.self_ty)
                    .ok()
            } else if let Some(rit) = self.rpit_iter_item
                && let TypeKind::Enum(et) = self.sema.types.get(rit)
                && let Some(ev) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
            {
                Some(ev.fields[0].ty)
            } else {
                None
            }
        } else {
            None
        };
        let body_is_unit_loop = explicit_ret.is_none() && {
            fn is_from_residual_call(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Call { callee, .. } => match &callee.kind {
                        ExprKind::Path { segs, .. } => {
                            segs.last().map(String::as_str) == Some("from_residual")
                        }
                        ExprKind::QualifiedPath(__qe) => {
                            let QualifiedPathExpr { item, .. } = __qe.as_ref();
                            item == "from_residual"
                        }
                        _ => false,
                    },
                    ExprKind::Block { block, .. } => {
                        block.tail.as_deref().is_some_and(is_from_residual_call)
                    }
                    _ => false,
                }
            }
            fn expr_has_value_return_or_try(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Closure { .. } | ExprKind::Async(_) => false,
                    ExprKind::Try(_) => true,
                    ExprKind::Return { value: Some(v) } => {
                        !matches!(&v.kind, ExprKind::Tuple(es) if es.is_empty())
                            && !is_from_residual_call(v)
                    }
                    ExprKind::Return { value: None } => false,
                    ExprKind::Block { block, .. }
                    | ExprKind::ConstBlock(block)
                    | ExprKind::Loop { body: block, .. } => block_has_value_return_or_try(block),
                    ExprKind::While(__wh) => {
                        let WhileExpr { cond, body, .. } = __wh.as_ref();
                        expr_has_value_return_or_try(cond) || block_has_value_return_or_try(body)
                    }
                    ExprKind::WhileLet(__wl) => {
                        let WhileLetExpr {
                            scrutinee, body, ..
                        } = __wl.as_ref();
                        expr_has_value_return_or_try(scrutinee)
                            || block_has_value_return_or_try(body)
                    }
                    ExprKind::For(__fe) => {
                        let ForExpr { iter, body, .. } = __fe.as_ref();
                        expr_has_value_return_or_try(iter) || block_has_value_return_or_try(body)
                    }
                    ExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => {
                        expr_has_value_return_or_try(cond)
                            || block_has_value_return_or_try(then_blk)
                            || else_expr
                                .as_deref()
                                .is_some_and(expr_has_value_return_or_try)
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        expr_has_value_return_or_try(scrutinee)
                            || block_has_value_return_or_try(then_blk)
                            || else_expr
                                .as_deref()
                                .is_some_and(expr_has_value_return_or_try)
                    }
                    ExprKind::Match { scrutinee, arms } => {
                        expr_has_value_return_or_try(scrutinee)
                            || arms.iter().any(|a| {
                                a.guard.as_ref().is_some_and(expr_has_value_return_or_try)
                                    || expr_has_value_return_or_try(&a.body)
                            })
                    }
                    ExprKind::Call { callee, args } => {
                        expr_has_value_return_or_try(callee)
                            || args.iter().any(expr_has_value_return_or_try)
                    }
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                        expr_has_value_return_or_try(receiver)
                            || args.iter().any(expr_has_value_return_or_try)
                    }
                    ExprKind::Binary { lhs, rhs, .. }
                    | ExprKind::Assign { lhs, rhs }
                    | ExprKind::CompoundAssign { lhs, rhs, .. }
                    | ExprKind::Index {
                        base: lhs,
                        index: rhs,
                    } => expr_has_value_return_or_try(lhs) || expr_has_value_return_or_try(rhs),
                    ExprKind::Unary { expr: inner, .. }
                    | ExprKind::Cast { expr: inner, .. }
                    | ExprKind::Field { base: inner, .. }
                    | ExprKind::Let {
                        scrutinee: inner, ..
                    } => expr_has_value_return_or_try(inner),
                    ExprKind::Break { value, .. } => {
                        value.as_deref().is_some_and(expr_has_value_return_or_try)
                    }
                    ExprKind::Tuple(es) | ExprKind::Array(es) => {
                        es.iter().any(expr_has_value_return_or_try)
                    }
                    ExprKind::ArrayRepeat { value, .. } => expr_has_value_return_or_try(value),
                    ExprKind::StructLit(__sl) => {
                        let StructLitExpr { fields, base, .. } = __sl.as_ref();
                        fields
                            .iter()
                            .any(|(_, fv)| expr_has_value_return_or_try(fv))
                            || base.as_deref().is_some_and(expr_has_value_return_or_try)
                    }
                    ExprKind::Range { start, end, .. } => {
                        start.as_deref().is_some_and(expr_has_value_return_or_try)
                            || end.as_deref().is_some_and(expr_has_value_return_or_try)
                    }
                    _ => false,
                }
            }
            fn block_has_value_return_or_try(b: &Block) -> bool {
                b.stmts.iter().any(|s| match &s.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt { init, else_blk, .. } = __ls.as_ref();
                        init.as_ref().is_some_and(expr_has_value_return_or_try)
                            || else_blk.as_ref().is_some_and(block_has_value_return_or_try)
                    }
                    StmtKind::Expr { expr, .. } => expr_has_value_return_or_try(expr),
                    StmtKind::Item(_) => false,
                }) || b.tail.as_deref().is_some_and(expr_has_value_return_or_try)
            }
            let mut cur = body;
            while let ExprKind::Block { block, .. } = &cur.kind {
                if let Some(t) = block.tail.as_deref() {
                    cur = t;
                } else {
                    break;
                }
            }
            matches!(
                cur.kind,
                ExprKind::For(_) | ExprKind::While(_) | ExprKind::WhileLet(_)
            ) || matches!(
                &cur.kind,
                ExprKind::Block { block, .. }
                    if block.tail.is_none() && !block_has_value_return_or_try(block)
            )
        };
        let mut inner_bc = BodyChecker {
            sema: self.sema,
            mod_id: self.mod_id,
            file: self.file,
            current_fn_id: None,
            self_ty: self.self_ty,
            impl_trait_id: self.impl_trait_id,
            ret_ty: if explicit_ret_is_unsized {
                TY_UNIT
            } else {
                explicit_ret.unwrap_or(TY_UNIT)
            },
            is_inferring_ret: (explicit_ret.is_none() && !body_is_unit_loop)
                || explicit_ret_is_unsized,
            rpit_needs_recheck: false,
            inferred_ret: None,
            provisional_try_ret: None,
            provisional_result_ok: (explicit_ret.is_none() && ret.is_none())
                .then_some(self.provisional_result_ok)
                .flatten(),
            provisional_result_err: explicit_ret
                .is_none()
                .then_some(self.provisional_result_err.or(tail_ok_err_ty))
                .flatten(),
            provisional_either_arm: None,
            closure_known_param_hints: Vec::new(),
            closure_local_inits: alloc::collections::BTreeMap::new(),
            partial_rpit_ret: closure_partial_ret,
            rpit_sig: None,
            rpit_iter_item: None,
            rpit_iter_wrapped: false,
            rpit_future_output: None,
            rpit_deref_target: None,
            arg_future_output: explicit_ret
                .is_none()
                .then_some(self.arg_future_output)
                .flatten(),
            expected_closure_sig: None,
            expected_rpit_assoc: None,
            nom_parser_ie: self.nom_parser_ie,
            split_tuple_try_ok: false,
            expected_closure_iter_item: None,
            rpit_inner_fn_sig: if consumed_rpit_inner {
                None
            } else {
                self.rpit_inner_fn_sig.clone()
            },
            expected_closure_partial_ret: None,
            expected_partial_ty: None,
            hint_collect_container: None,
            expected_iter_elem_trait_bound: None,
            pending_arg0_hint: None,
            try_ok_hint: if explicit_ret.is_none() && ret.is_none() {
                self.try_ok_hint
            } else {
                None
            },
            try_err_hint: inherited_try_err,
            try_block_label: None,
            outer_fn_ret_ty: None,
            param_into_hints: self.param_into_hints.clone(),
            param_trait_bound_hints: self.param_trait_bound_hints.clone(),
            type_param_trait_bounds: self.type_param_trait_bounds.clone(),
            assoc_ty_param_bounds: self.assoc_ty_param_bounds.clone(),
            ty_trait_bound_hints: self.ty_trait_bound_hints.clone(),
            type_param_vars: self.type_param_vars.clone(),
            locals: Vec::new(),
            uninit_locals: alloc::collections::BTreeSet::new(),
            scopes: vec![BTreeMap::new()],
            local_consts: self.local_consts.clone(),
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
            hint_env: super::body::HintEnv::new(),
            hint_target_gid: None,
            hint_inner_target_gid: None,
            hint_target_seed_types: BTreeMap::new(),
            hint_ctor_chain: Vec::new(),
            hint_partial_idx_ty: None,
            hint_partial_val_ty: None,
            hint_partial_array_len: None,
            hint_partial_tuple_slots: if explicit_ret.is_none() {
                self.hint_partial_tuple_slots.clone()
            } else {
                Vec::new()
            },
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
            rechecking_deferred_block: self.rechecking_deferred_block,
            deferred_recheck_closures: BTreeMap::new(),
            cur_local_block_span: Span::DUMMY,
            solved_call_hints: BTreeMap::new(),
        };

        let mut fn_params: Vec<(LocalId, TypeId)> = Vec::new();
        let call_env_param_ty = if consumes_env { env_ty } else { env_ptr_ty };
        // Pre-register a top-level RPIT closure's `env_ty`, `FnSig`, and `ClosureInfo`
        // before checking its body so mutually recursive RPIT combinators (e.g.
        // `fn anything() -> impl Parser { move |input| { ... anything() ... } }`)
        // observe the real closure type instead of the placeholder `()`.
        let pre_rpit_closure = if self.is_inferring_ret
            && self.scopes.len() <= 2
            && self.rpit_iter_item.is_none()
            && self.rpit_future_output.is_none()
            && self
                .partial_rpit_ret
                .as_ref()
                .is_none_or(|(_, te, _)| matches!(te.kind, TypeExprKind::Infer))
            && let Some(cur_fid) = self.current_fn_id
            && inner_bc.sema.fn_sigs[cur_fid.0 as usize].is_rpit
            && inner_bc.sema.fn_sigs[cur_fid.0 as usize].ret == TY_UNIT
            && let Some(known_ret) = explicit_ret
        {
            let pre_pfid = if is_non_capturing {
                let pfid = FnId(inner_bc.sema.fn_sigs.len() as u32);
                let plink = format!("__rs_closure_fn_{}", pfid.0);
                inner_bc.sema.fn_sigs.push(FnSig {
                    name: format!("{env_name}_fn"),
                    link_name: plink,
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: true,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    self_param: None,
                    params: param_tys.clone(),
                    ret: known_ret,
                    rpit_sig: None,
                    is_rpit: false,
                    needs_rpit_body: false,
                });
                Some(pfid)
            } else {
                None
            };
            let pre_cfid = FnId(inner_bc.sema.fn_sigs.len() as u32);
            let clink = format!("__rs_closure_call_{}", pre_cfid.0);
            let mut call_param_tys = Vec::with_capacity(param_tys.len() + 1);
            call_param_tys.push(call_env_param_ty);
            call_param_tys.extend_from_slice(&param_tys);
            inner_bc.sema.fn_sigs.push(FnSig {
                name: env_name.clone(),
                link_name: clink,
                is_exported: false,
                is_c_abi: false,
                is_inline: true,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                self_param: None,
                params: call_param_tys,
                ret: known_ret,
                rpit_sig: None,
                is_rpit: false,
                needs_rpit_body: false,
            });
            inner_bc.sema.closures.insert(
                env_ty,
                ClosureInfo {
                    env_ty,
                    call_fn: pre_cfid,
                    plain_fn: pre_pfid,
                    params: param_tys.clone(),
                    ret: known_ret,
                    consumes_env,
                    wildcard_ref_param_mask,
                },
            );
            inner_bc.sema.fn_sigs[cur_fid.0 as usize].ret = env_ty;
            Some((pre_cfid, pre_pfid))
        } else {
            None
        };
        if !is_non_capturing {
            let env_lid = inner_bc.alloc_local(
                String::from("__env"),
                call_env_param_ty,
                consumes_env,
                true,
                span,
            );
            fn_params.push((env_lid, call_env_param_ty));
            inner_bc.captured_env = Some(CapturedEnv {
                env_local: env_lid,
                env_ty,
                env_by_val: consumes_env,
                vars: cap_map,
                field_vars: field_cap_map,
            });
        }

        let mut param_stmts = Vec::new();
        for (i, (cp, &pty)) in params.iter().zip(param_tys.iter()).enumerate() {
            match &cp.pat.kind {
                PatKind::Ident {
                    is_mut,
                    by_ref: false,
                    name,
                    subpat: None,
                } => {
                    let lid = inner_bc.alloc_local(name.clone(), pty, *is_mut, true, cp.span);
                    inner_bc.bind_local(name.clone(), lid);
                    {
                        let base_ty = inner_bc.sema.types.deref_inner(pty).unwrap_or(pty);
                        if !inner_bc.sema.types.is_numeric(base_ty)
                            && !matches!(
                                inner_bc.sema.types.get(base_ty),
                                TypeKind::Bool
                                    | TypeKind::Char
                                    | TypeKind::Unit
                                    | TypeKind::Str
                                    | TypeKind::Slice(_)
                            )
                            && inner_bc.ty_trait_bound_hints.contains_key(&base_ty)
                        {
                            inner_bc.type_param_vars.insert(name.clone());
                        }
                    }
                    fn_params.push((lid, pty));
                }
                PatKind::Wildcard => {
                    let lid = inner_bc.alloc_local(format!("__arg{i}"), pty, false, true, cp.span);
                    fn_params.push((lid, pty));
                }
                _ => {
                    let lid = inner_bc.alloc_local(format!("__arg{i}"), pty, true, true, cp.span);
                    fn_params.push((lid, pty));
                    let hpat = inner_bc.check_pat(&cp.pat, pty)?;
                    param_stmts.push(HirStmt::Let {
                        pat: Box::new(hpat),
                        init: Some(Box::new(HirExpr {
                            kind: HirExprKind::Local(lid),
                            ty: pty,
                            span: cp.span,
                        })),
                        span: cp.span,
                    });
                }
            }
        }

        // If an unannotated closure body has an early `return None;` before a concrete
        // tail expression (e.g. `iter::from_fn(move || { if done { return None; } Some(x) })`),
        // pre-infer the tail expression's type so early `return None;` receives `Option<T>`.
        fn expr_has_return(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Return { .. } => true,
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    expr_has_return(cond)
                        || block_has_return(then_blk)
                        || else_expr.as_deref().is_some_and(expr_has_return)
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    expr_has_return(scrutinee)
                        || block_has_return(then_blk)
                        || else_expr.as_deref().is_some_and(expr_has_return)
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    block_has_return(block)
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    block_has_return(block)
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body: block, .. } = __wl.as_ref();
                    block_has_return(block)
                }
                ExprKind::For(__fe) => {
                    let ForExpr { body: block, .. } = __fe.as_ref();
                    block_has_return(block)
                }
                ExprKind::Match { scrutinee, arms } => {
                    expr_has_return(scrutinee) || arms.iter().any(|a| expr_has_return(&a.body))
                }
                _ => false,
            }
        }
        fn block_has_return(b: &Block) -> bool {
            b.stmts.iter().any(|s| match &s.kind {
                StmtKind::Expr { expr, .. } => expr_has_return(expr),
                StmtKind::Let(__ls) => {
                    let LetStmt { init, else_blk, .. } = __ls.as_ref();
                    init.as_ref().is_some_and(expr_has_return)
                        || else_blk.as_ref().is_some_and(block_has_return)
                }
                StmtKind::Item(_) => false,
            }) || b.tail.as_deref().is_some_and(expr_has_return)
        }
        let mut explicit_ret = explicit_ret;
        let infer_tail_opt = |ibc: &mut BodyChecker<'_>, e: &Expr| -> Option<TypeId> {
            ibc.quick_infer_expr_ty(e)
                .filter(|&t| t != TY_NEVER)
                .or_else(|| {
                    if let ExprKind::Call { callee, args } = &e.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some("Some")
                        && let Some(inner_t) = ibc.quick_infer_expr_ty(&args[0])
                        && let Some(opt_gid) = ibc.sema.core_option_gid()
                    {
                        ibc.sema
                            .instantiate_generic_type_mono(
                                opt_gid,
                                vec![super::generics::MonoArg::Type(inner_t)],
                                e.span,
                            )
                            .ok()
                    } else if let ExprKind::If {
                        then_blk,
                        else_expr: Some(ee),
                        ..
                    } = &e.kind
                        && let Some(poll_gid) = ibc.sema.core_poll_gid()
                    {
                        let is_pending = |x: &Expr| -> bool {
                            let mut c = x;
                            while let ExprKind::Block { block: b, .. } = &c.kind {
                                if let Some(t) = b.tail.as_deref() {
                                    c = t;
                                } else {
                                    break;
                                }
                            }
                            matches!(
                                &c.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("Pending")
                            )
                        };
                        let resolve_into_poll_inner = |ibc: &mut BodyChecker<'_>,
                                                       x: &Expr|
                         -> Option<TypeId> {
                            let mut c = x;
                            while let ExprKind::Block { block: b, .. } = &c.kind {
                                if let Some(t) = b.tail.as_deref() {
                                    c = t;
                                } else {
                                    break;
                                }
                            }
                            let inner = match &c.kind {
                                ExprKind::MethodCall(__mc)
                                    if let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ty_args,
                                    } = __mc.as_ref()
                                        && method == "into"
                                        && args.is_empty()
                                        && ty_args.is_empty() =>
                                {
                                    receiver.as_ref()
                                }
                                ExprKind::Call { callee, args }
                                    if args.len() == 1
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, .. }
                                                if segs.last().map(String::as_str) == Some("Ready")
                                        ) =>
                                {
                                    &args[0]
                                }
                                _ => return None,
                            };
                            if let Some(t) = ibc.quick_infer_expr_ty(inner) {
                                return Some(t);
                            }
                            if let ExprKind::Call { callee, args } = &inner.kind
                                && args.len() == 1
                                && let ExprKind::QualifiedPath(__qe) = &callee.kind
                                && let QualifiedPathExpr {
                                    self_ty: qself,
                                    trait_path: None,
                                    item,
                                    ..
                                } = __qe.as_ref()
                                && matches!(item.as_str(), "Ok" | "Err")
                                && let TypeExprKind::Path { segs, args: pargs } = &qself.kind
                                && pargs.len() == 2
                                && let Some(rgid) = ibc
                                    .sema
                                    .resolve_generic_type_path(segs, ibc.mod_id)
                                    .map(|g| ibc.unwrap_generic_type_alias(g))
                                && Some(rgid) == ibc.sema.core_result_gid()
                            {
                                let arg_ty = ibc.quick_infer_expr_ty(&args[0])?;
                                let (ok_ty, err_ty) = if item == "Ok" {
                                    let GenericArg::Type(err_te) = &pargs[1] else {
                                        return None;
                                    };
                                    let et = ibc
                                        .sema
                                        .resolve_type(err_te, ibc.mod_id, ibc.self_ty)
                                        .ok()?;
                                    (arg_ty, et)
                                } else {
                                    let GenericArg::Type(ok_te) = &pargs[0] else {
                                        return None;
                                    };
                                    let ot = ibc
                                        .sema
                                        .resolve_type(ok_te, ibc.mod_id, ibc.self_ty)
                                        .ok()?;
                                    (ot, arg_ty)
                                };
                                return ibc
                                    .sema
                                    .instantiate_generic_type_mono(
                                        rgid,
                                        vec![
                                            super::generics::MonoArg::Type(ok_ty),
                                            super::generics::MonoArg::Type(err_ty),
                                        ],
                                        inner.span,
                                    )
                                    .ok();
                            }
                            None
                        };
                        let other_inner = if is_pending(ee) {
                            then_blk
                                .tail
                                .as_deref()
                                .and_then(|t| resolve_into_poll_inner(ibc, t))
                        } else if then_blk.tail.as_deref().is_some_and(is_pending) {
                            resolve_into_poll_inner(ibc, ee)
                        } else {
                            None
                        };
                        other_inner.and_then(|it| {
                            ibc.sema
                                .instantiate_generic_type_mono(
                                    poll_gid,
                                    vec![super::generics::MonoArg::Type(it)],
                                    e.span,
                                )
                                .ok()
                        })
                    } else {
                        None
                    }
                })
        };
        if explicit_ret.is_none()
            && let ExprKind::Block { block, .. } = &body.kind
            && let Some(tail) = block.tail.as_deref()
            && (block_has_return(block)
                || matches!(
                    tail.kind,
                    ExprKind::If { .. } | ExprKind::IfLet(_) | ExprKind::Match { .. }
                ))
        {
            let mark = inner_bc.hint_env.len();
            for (st_idx, st) in block.stmts.iter().enumerate() {
                if let StmtKind::Let(__ls) = &st.kind
                    && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                {
                    let bty = ty
                        .as_ref()
                        .filter(|te| !super::body::type_expr_has_infer(te))
                        .and_then(|te| {
                            inner_bc
                                .sema
                                .resolve_type(te, inner_bc.mod_id, inner_bc.self_ty)
                                .ok()
                        })
                        .or_else(|| {
                            init.as_ref()
                                .and_then(|ie| inner_bc.quick_infer_expr_ty(ie))
                        })
                        .or_else(|| {
                            if let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                                && let Some(ie) = init
                            {
                                let rem = &block.stmts[st_idx + 1..];
                                let prev_tg = inner_bc.hint_target_gid;
                                inner_bc.hint_target_gid =
                                    inner_bc.extract_unannotated_ctor_gid(ie);
                                let h = inner_bc
                                    .infer_collection_ctor_hint(
                                        name,
                                        ie,
                                        rem,
                                        Some(tail),
                                        None,
                                        false,
                                    )
                                    .or_else(|| {
                                        inner_bc.infer_local_hint(name, rem, Some(tail), None)
                                    });
                                inner_bc.hint_target_gid = prev_tg;
                                h
                            } else {
                                None
                            }
                        });
                    if let Some(bt) = bty {
                        inner_bc.push_pat_hint_bindings(pat, bt, "");
                    }
                }
            }
            let pre_tail = infer_tail_opt(&mut inner_bc, tail).or_else(|| {
                // Combine `tail = Ok(ok_expr)` with early `return Err(err_expr)` in `block.stmts`
                // (e.g. `|| { ensure!(cond, "..."); Ok(()) }`).
                type PatCtx<'b> = Option<(&'b Expr, &'b Pat)>;
                fn collect_return_exprs<'b>(
                    e: &'b Expr,
                    ctx: PatCtx<'b>,
                    out: &mut Vec<(PatCtx<'b>, &'b Expr)>,
                ) {
                    match &e.kind {
                        ExprKind::Return { value: Some(v) } => out.push((ctx, v)),
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => {
                            collect_return_exprs(cond, ctx, out);
                            collect_block_returns(then_blk, ctx, out);
                            if let Some(ee) = else_expr {
                                collect_return_exprs(ee, ctx, out);
                            }
                        }
                        ExprKind::IfLet(__il) => { let IfLetExpr {
                            pat,
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                            collect_return_exprs(scrutinee, ctx, out);
                            collect_block_returns(then_blk, Some((scrutinee.as_ref(), pat)), out);
                            if let Some(ee) = else_expr {
                                collect_return_exprs(ee, ctx, out);
                            }
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. } => {
                            collect_block_returns(block, ctx, out)
                        }
                        ExprKind::While(__wh) => { let WhileExpr { body: block, .. } = __wh.as_ref(); collect_block_returns(block, ctx, out) }
                        ExprKind::WhileLet(__wl) => { let WhileLetExpr { body: block, .. } = __wl.as_ref(); collect_block_returns(block, ctx, out) }
                        ExprKind::For(__fe) => { let ForExpr { body: block, .. } = __fe.as_ref(); collect_block_returns(block, ctx, out) }
                        ExprKind::Match { scrutinee, arms } => {
                            collect_return_exprs(scrutinee, ctx, out);
                            for a in arms {
                                collect_return_exprs(
                                    &a.body,
                                    Some((scrutinee.as_ref(), &a.pat)),
                                    out,
                                );
                            }
                        }
                        _ => {}
                    }
                }
                fn collect_block_returns<'b>(
                    b: &'b Block,
                    ctx: PatCtx<'b>,
                    out: &mut Vec<(PatCtx<'b>, &'b Expr)>,
                ) {
                    for s in &b.stmts {
                        match &s.kind {
                            StmtKind::Expr { expr, .. } => collect_return_exprs(expr, ctx, out),
                            StmtKind::Let(__ls) => { let LetStmt { init, else_blk, .. } = __ls.as_ref();
                                if let Some(ie) = init {
                                    collect_return_exprs(ie, ctx, out);
                                }
                                if let Some(eb) = else_blk {
                                    collect_block_returns(eb, ctx, out);
                                }
                            }
                            StmtKind::Item(_) => {}
                        }
                    }
                    if let Some(t) = &b.tail {
                        collect_return_exprs(t, ctx, out);
                    }
                }
                fn collect_tail_leaves<'b>(
                    e: &'b Expr,
                    ctx: PatCtx<'b>,
                    out: &mut Vec<(PatCtx<'b>, &'b Expr)>,
                ) {
                    match &e.kind {
                        ExprKind::Block { block, .. } => {
                            if let Some(t) = block.tail.as_deref() {
                                collect_tail_leaves(t, ctx, out);
                            }
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            for a in arms {
                                collect_tail_leaves(
                                    &a.body,
                                    Some((scrutinee.as_ref(), &a.pat)),
                                    out,
                                );
                            }
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            if let Some(t) = then_blk.tail.as_deref() {
                                collect_tail_leaves(t, ctx, out);
                            }
                            if let Some(ee) = else_expr.as_deref() {
                                collect_tail_leaves(ee, ctx, out);
                            }
                        }
                        ExprKind::IfLet(__il) => { let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref(); if let Some(t) = then_blk.tail.as_deref() {
                                collect_tail_leaves(t, ctx, out);
                            }
                            if let Some(ee) = else_expr.as_deref() {
                                collect_tail_leaves(ee, ctx, out);
                            } }
                        _ => out.push((ctx, e)),
                    }
                }
                let mut ret_exprs = Vec::new();
                collect_block_returns(block, None, &mut ret_exprs);
                collect_tail_leaves(tail, None, &mut ret_exprs);
                let stmt_hint_mark = inner_bc.hint_env.len();
                let mut map_err_nested_err: Option<TypeId> = None;
                fn push_block_lets(
                    ibc: &mut BodyChecker<'_>,
                    b: &Block,
                    map_err_nested_err: &mut Option<TypeId>,
                ) {
                    for s in &b.stmts {
                        match &s.kind {
                            StmtKind::Let(__ls) if let LetStmt {
                                pat,
                                init: Some(ie),
                                ..
                            } = __ls.as_ref() => {
                                if let ExprKind::Try(inner) = &ie.kind {
                                    if let ExprKind::MethodCall(__mc) = &inner.kind && let MethodCallExpr {
                                        receiver,
                                        method,
                                        args: margs,
                                        ..
                                    } = __mc.as_ref()
                                        && method == "map_err"
                                        && margs.len() == 1
                                        && matches!(
                                            &margs[0].kind,
                                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && segs.last().map(String::as_str) == Some("Err")
                                        )
                                        && let Some(rt) = ibc.quick_infer_expr_ty(receiver)
                                        && let TypeKind::Enum(et) = ibc.sema.types.get(rt).clone()
                                    {
                                        if let Some(okv) = et
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                        {
                                            ibc.push_pat_hint_bindings(pat, okv.fields[0].ty, "");
                                        }
                                        if map_err_nested_err.is_none()
                                            && let Some(errv) = et
                                                .variants
                                                .iter()
                                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                        {
                                            *map_err_nested_err = Some(errv.fields[0].ty);
                                        }
                                    } else if let Some(it) = ibc.quick_infer_expr_ty(inner)
                                        && let TypeKind::Enum(et) = ibc.sema.types.get(it).clone()
                                        && let Some(okv) = et.variants.iter().find(|v| {
                                            matches!(v.name.as_str(), "Ok" | "Some")
                                                && v.fields.len() == 1
                                        })
                                    {
                                        ibc.push_pat_hint_bindings(pat, okv.fields[0].ty, "");
                                    }
                                } else if let Some(t) = ibc.quick_infer_expr_ty(ie) {
                                    ibc.push_pat_hint_bindings(pat, t, "");
                                }
                            }
                            StmtKind::Expr { expr, .. } => match &expr.kind {
                                ExprKind::Loop { body: wb, .. }
                                | ExprKind::Block { block: wb, .. } => {
                                    push_block_lets(ibc, wb, map_err_nested_err);
                                }
                                ExprKind::While(__wh) => { let WhileExpr { body: wb, .. } = __wh.as_ref(); push_block_lets(ibc, wb, map_err_nested_err); }
                                _ => {}
                            },
                            _ => {}
                        }
                    }
                }
                push_block_lets(&mut inner_bc, block, &mut map_err_nested_err);
                let mut ok_ty: Option<TypeId> = None;
                let mut err_ty: Option<TypeId> = None;
                let mut wrap_option = false;
                let mut wrap_poll = false;
                for &(ctx, re) in &ret_exprs {
                    let mut cur_re = re;
                    let mut in_some = false;
                    let mut in_ready = false;
                    if let ExprKind::Call { callee, args } = &cur_re.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        match segs.last().map(String::as_str) {
                            Some("Some") => {
                                cur_re = &args[0];
                                in_some = true;
                            }
                            Some("Ready") => {
                                cur_re = &args[0];
                                in_ready = true;
                            }
                            _ => {}
                        }
                    }
                    if let ExprKind::Call { callee, args } = &cur_re.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && (__pa.parent_ty_args().is_empty() || __pa.parent_ty_args().len() == 2)
                        && (__pa.ty_args().is_empty() || __pa.ty_args().len() == 2)
                        && matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                    { let parent_ty_args = __pa.parent_ty_args(); let ty_args = __pa.ty_args();
                        let res_targs = if !ty_args.is_empty() {
                            ty_args
                        } else {
                            parent_ty_args
                        };
                        if res_targs.len() == 2 {
                            if ok_ty.is_none()
                                && let GenericArg::Type(ote) = &res_targs[0]
                                && !super::body::type_expr_has_infer(ote)
                                && let Ok(ot) = inner_bc.sema.resolve_type(
                                    ote,
                                    inner_bc.mod_id,
                                    inner_bc.self_ty,
                                )
                            {
                                ok_ty = Some(ot);
                                if in_some {
                                    wrap_option = true;
                                }
                                if in_ready {
                                    wrap_poll = true;
                                }
                            }
                            if err_ty.is_none()
                                && let GenericArg::Type(ete) = &res_targs[1]
                                && !super::body::type_expr_has_infer(ete)
                                && let Ok(et) = inner_bc.sema.resolve_type(
                                    ete,
                                    inner_bc.mod_id,
                                    inner_bc.self_ty,
                                )
                            {
                                err_ty = Some(et);
                                if in_some {
                                    wrap_option = true;
                                }
                                if in_ready {
                                    wrap_poll = true;
                                }
                            }
                        }
                        let pmark = inner_bc.hint_env.len();
                        if let Some((scrut, pat)) = ctx
                            && let Some(sty) = inner_bc.quick_infer_expr_ty(scrut)
                        {
                            inner_bc.push_pat_hint_bindings(pat, sty, "");
                        }
                        match segs.last().map(String::as_str) {
                            Some("Ok") if ok_ty.is_none() => {
                                let is_bare_none = matches!(
                                    &args[0].kind,
                                    ExprKind::Path { segs, args: __pa }
                                        if __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && segs.last().map(String::as_str) == Some("None")
                                );
                                if !is_bare_none {
                                    ok_ty = infer_tail_opt(&mut inner_bc, &args[0]);
                                }
                                if ok_ty.is_none()
                                    && let ExprKind::Tuple(es) = &args[0].kind
                                    && let Some((pr_mod, pr_te, _)) =
                                        inner_bc.partial_rpit_ret.clone()
                                    && let TypeExprKind::Tuple(pts) = &pr_te.kind
                                    && es.len() == pts.len()
                                {
                                    let mut elem_tys = Vec::with_capacity(es.len());
                                    let mut all_ok = true;
                                    for (e, pte) in es.iter().zip(pts.iter()) {
                                        let et = if !super::body::type_expr_has_infer(pte) {
                                            inner_bc
                                                .sema
                                                .resolve_type(pte, pr_mod, inner_bc.self_ty)
                                                .ok()
                                        } else {
                                            inner_bc.quick_infer_expr_ty(e)
                                        };
                                        if let Some(t) = et {
                                            elem_tys.push(t);
                                        } else {
                                            all_ok = false;
                                            break;
                                        }
                                    }
                                    if all_ok {
                                        ok_ty = Some(inner_bc.sema.types.intern_tuple(elem_tys));
                                    }
                                }
                                if ok_ty.is_some() && in_some {
                                    wrap_option = true;
                                }
                                if ok_ty.is_some() && in_ready {
                                    wrap_poll = true;
                                }
                            }
                            Some("Err") if err_ty.is_none() => {
                                if let Some(nested_err) = map_err_nested_err
                                    && let ExprKind::Call {
                                        callee: ic,
                                        args: iargs,
                                    } = &args[0].kind
                                    && iargs.len() == 1
                                    && matches!(
                                        &ic.kind,
                                        ExprKind::Path { segs: isegs, args: __pa } if __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && isegs.last().map(String::as_str) == Some("Ok")
                                    )
                                    && let Some(iok) = inner_bc.quick_infer_expr_ty(&iargs[0])
                                    && let Some(res_gid) = inner_bc.sema.core_result_gid()
                                {
                                    err_ty = inner_bc
                                        .sema
                                        .instantiate_generic_type_mono(
                                            res_gid,
                                            vec![
                                                super::generics::MonoArg::Type(iok),
                                                super::generics::MonoArg::Type(nested_err),
                                            ],
                                            args[0].span,
                                        )
                                        .ok();
                                }
                                if err_ty.is_none() {
                                    let saved_prok = inner_bc.provisional_result_ok.take();
                                    let saved_proe = inner_bc.provisional_result_err.take();
                                    err_ty = inner_bc.quick_infer_expr_ty(&args[0]).or_else(|| {
                                        inner_bc.check_expr(&args[0], None).ok().map(|h| h.ty)
                                    });
                                    inner_bc.provisional_result_ok = saved_prok;
                                    inner_bc.provisional_result_err = saved_proe;
                                }
                                if err_ty.is_some() && in_some {
                                    wrap_option = true;
                                }
                                if err_ty.is_some() && in_ready {
                                    wrap_poll = true;
                                }
                            }
                            _ => {}
                        }
                        inner_bc.hint_env.truncate(pmark);
                    }
                }
                inner_bc.hint_env.truncate(stmt_hint_mark);
                if ok_ty.is_none() {
                    ok_ty = inner_bc.provisional_result_ok.or(inner_bc.try_ok_hint);
                }
                if err_ty.is_none() {
                    err_ty = inner_bc.provisional_result_err;
                }
                if err_ty.is_none() {
                    fn find_try_err_in_expr(ibc: &mut BodyChecker<'_>, e: &Expr) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::Try(inner) => {
                                let it = ibc.quick_infer_expr_ty(inner)?;
                                if let TypeKind::Enum(et) = ibc.sema.types.get(it) {
                                    return et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                                        .map(|v| v.fields[0].ty);
                                }
                                None
                            }
                            ExprKind::Block { block, .. } => find_try_err_in_block(ibc, block),
                            ExprKind::If {
                                cond,
                                then_blk,
                                else_expr,
                            } => find_try_err_in_expr(ibc, cond)
                                .or_else(|| find_try_err_in_block(ibc, then_blk))
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| find_try_err_in_expr(ibc, ee))
                                }),
                            ExprKind::IfLet(__il) => { let IfLetExpr {
                                scrutinee,
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref(); find_try_err_in_expr(ibc, scrutinee)
                                .or_else(|| find_try_err_in_block(ibc, then_blk))
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| find_try_err_in_expr(ibc, ee))
                                }) },
                            ExprKind::MethodCall(__mc) => { let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                                find_try_err_in_expr(ibc, receiver).or_else(|| {
                                    args.iter().find_map(|a| find_try_err_in_expr(ibc, a))
                                })
                            }
                            ExprKind::Call { callee, args } => find_try_err_in_expr(ibc, callee)
                                .or_else(|| args.iter().find_map(|a| find_try_err_in_expr(ibc, a))),
                            ExprKind::Match { scrutinee, arms } => {
                                find_try_err_in_expr(ibc, scrutinee).or_else(|| {
                                    arms.iter().find_map(|arm| {
                                        arm.guard
                                            .as_ref()
                                            .and_then(|g| find_try_err_in_expr(ibc, g))
                                            .or_else(|| find_try_err_in_expr(ibc, &arm.body))
                                    })
                                })
                            }
                            ExprKind::For(__fe) => { let ForExpr { iter, body, .. } = __fe.as_ref(); find_try_err_in_expr(ibc, iter)
                                .or_else(|| find_try_err_in_block(ibc, body)) },
                            ExprKind::While(__wh) => { let WhileExpr { cond, body, .. } = __wh.as_ref(); find_try_err_in_expr(ibc, cond)
                                .or_else(|| find_try_err_in_block(ibc, body)) },
                            ExprKind::WhileLet(__wl) => { let WhileLetExpr {
                                scrutinee, body, ..
                            } = __wl.as_ref(); find_try_err_in_expr(ibc, scrutinee)
                                .or_else(|| find_try_err_in_block(ibc, body)) },
                            ExprKind::Loop { body, .. } => find_try_err_in_block(ibc, body),
                            _ => None,
                        }
                    }
                    fn find_try_err_in_block(
                        ibc: &mut BodyChecker<'_>,
                        b: &Block,
                    ) -> Option<TypeId> {
                        for s in &b.stmts {
                            match &s.kind {
                                StmtKind::Expr { expr, .. } => {
                                    if let Some(et) = find_try_err_in_expr(ibc, expr) {
                                        return Some(et);
                                    }
                                }
                                StmtKind::Let(__ls) => { let LetStmt { init, else_blk, .. } = __ls.as_ref();
                                    if let Some(ie) = init
                                        && let Some(et) = find_try_err_in_expr(ibc, ie)
                                    {
                                        return Some(et);
                                    }
                                    if let Some(eb) = else_blk
                                        && let Some(et) = find_try_err_in_block(ibc, eb)
                                    {
                                        return Some(et);
                                    }
                                }
                                StmtKind::Item(_) => {}
                            }
                        }
                        b.tail.as_deref().and_then(|t| find_try_err_in_expr(ibc, t))
                    }
                    err_ty = find_try_err_in_block(&mut inner_bc, block);
                }
                if let (Some(ot), Some(et)) = (ok_ty, err_ty)
                    && let Some(res_gid) = inner_bc.sema.core_result_gid()
                {
                    let res_ty = inner_bc
                        .sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![
                                super::generics::MonoArg::Type(ot),
                                super::generics::MonoArg::Type(et),
                            ],
                            tail.span,
                        )
                        .ok();
                    if wrap_option {
                        res_ty.and_then(|rt| {
                            let ogid = inner_bc.sema.core_option_gid()?;
                            inner_bc
                                .sema
                                .instantiate_generic_type_mono(
                                    ogid,
                                    vec![super::generics::MonoArg::Type(rt)],
                                    tail.span,
                                )
                                .ok()
                        })
                    } else if wrap_poll {
                        res_ty.and_then(|rt| {
                            let pgid = inner_bc.sema.core_poll_gid()?;
                            inner_bc
                                .sema
                                .instantiate_generic_type_mono(
                                    pgid,
                                    vec![super::generics::MonoArg::Type(rt)],
                                    tail.span,
                                )
                                .ok()
                        })
                    } else {
                        res_ty
                    }
                } else {
                    if !wrap_option && !wrap_poll && let Some(ot) = ok_ty {
                        inner_bc.provisional_result_ok = Some(ot);
                    }
                    if let Some(et) = err_ty {
                        inner_bc.provisional_result_err = Some(et);
                    }
                    fn peel_some(e: &Expr) -> (&Expr, bool) {
                        if let ExprKind::Call { callee, args } = &e.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && segs.last().map(String::as_str) == Some("Some")
                        {
                            (&args[0], true)
                        } else {
                            (e, false)
                        }
                    }
                    let mut tup_wrap_opt = false;
                    let tup_arity = ret_exprs.iter().find_map(|(_, re)| {
                        let (inner, is_some) = peel_some(re);
                        match &inner.kind {
                            ExprKind::Tuple(es) if !es.is_empty() => {
                                if is_some {
                                    tup_wrap_opt = true;
                                }
                                Some(es.len())
                            }
                            _ => None,
                        }
                    });
                    if let Some(k) = tup_arity {
                        let mut slot_ty: Vec<Option<TypeId>> = vec![None; k];
                        let mut slot_ok: Vec<Option<TypeId>> = vec![None; k];
                        let mut slot_err: Vec<Option<TypeId>> = vec![None; k];
                        let tup_stmt_mark = inner_bc.hint_env.len();
                        push_block_lets(&mut inner_bc, block, &mut None);
                        for &(ctx, re) in &ret_exprs {
                            let (inner, _) = peel_some(re);
                            let ExprKind::Tuple(es) = &inner.kind else {
                                continue;
                            };
                            if es.len() != k {
                                continue;
                            }
                            let pmark = inner_bc.hint_env.len();
                            if let Some((scrut, pat)) = ctx
                                && let Some(sty) = inner_bc.quick_infer_expr_ty(scrut)
                            {
                                inner_bc.push_pat_hint_bindings(pat, sty, "");
                            }
                            for (j, ej) in es.iter().enumerate() {
                                if let ExprKind::Call { callee, args } = &ej.kind
                                    && args.len() == 1
                                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                {
                                    match segs.last().map(String::as_str) {
                                        Some("Ok") if slot_ok[j].is_none() => {
                                            slot_ok[j] = inner_bc.quick_infer_expr_ty(&args[0]);
                                            continue;
                                        }
                                        Some("Err") if slot_err[j].is_none() => {
                                            slot_err[j] = inner_bc.quick_infer_expr_ty(&args[0]);
                                            continue;
                                        }
                                        _ => {}
                                    }
                                }
                                if slot_ty[j].is_none()
                                    && let Some(t) = inner_bc.quick_infer_expr_ty(ej)
                                {
                                    slot_ty[j] = Some(t);
                                }
                            }
                            inner_bc.hint_env.truncate(pmark);
                        }
                        inner_bc.hint_env.truncate(tup_stmt_mark);
                        if let Some(res_gid) = inner_bc.sema.core_result_gid() {
                            for j in 0..k {
                                if slot_ty[j].is_none()
                                    && let (Some(ot), Some(et)) = (slot_ok[j], slot_err[j])
                                    && let Ok(rt) = inner_bc.sema.instantiate_generic_type_mono(
                                        res_gid,
                                        vec![
                                            super::generics::MonoArg::Type(ot),
                                            super::generics::MonoArg::Type(et),
                                        ],
                                        tail.span,
                                    )
                                {
                                    slot_ty[j] = Some(rt);
                                }
                            }
                        }
                        if slot_ty.iter().all(Option::is_some) {
                            let elems: Vec<TypeId> = slot_ty.into_iter().flatten().collect();
                            let tup_ty = inner_bc.sema.types.intern_tuple(elems);
                            if tup_wrap_opt {
                                inner_bc.sema.core_option_gid().and_then(|ogid| {
                                    inner_bc
                                        .sema
                                        .instantiate_generic_type_mono(
                                            ogid,
                                            vec![super::generics::MonoArg::Type(tup_ty)],
                                            tail.span,
                                        )
                                        .ok()
                                })
                            } else {
                                Some(tup_ty)
                            }
                        } else {
                            if !tup_wrap_opt && slot_ty.iter().any(Option::is_some) {
                                inner_bc.hint_partial_tuple_slots = slot_ty;
                            }
                            None
                        }
                    } else {
                        // `tokio::select!` expands into `poll_fn(|cx| { ready!(...); ... return Poll::Ready(__tokio_select_util::Out::_k(out)); ... })`
                        // where `futures` is a local tuple `&mut (F0, F1, ...)` and `Out<T0, T1, ...>`'s args are `<Fk as Future>::Output`.
                        let mut select_poll: Option<TypeId> = None;
                        if let Some(poll_gid) = inner_bc.sema.core_poll_gid()
                            && let Some(fut_tid) = inner_bc.sema.core_trait_id("future", "Future")
                            && let Some(fut_var_ty) = self
                                .scopes
                                .iter()
                                .rev()
                                .find_map(|sc| {
                                    sc.get("futures").copied().or_else(|| {
                                        sc.iter().find_map(|(k, &v)| {
                                            k.starts_with("futures__hyg_").then_some(v)
                                        })
                                    })
                                })
                                .map(|lid| self.locals[lid.0 as usize].ty)
                        {
                            let mut cur_t = fut_var_ty;
                            while let TypeKind::Ref { inner, .. } = *inner_bc.sema.types.get(cur_t)
                            {
                                cur_t = inner;
                            }
                            if let TypeKind::Tuple(ftup) = inner_bc.sema.types.get(cur_t).clone()
                                && !ftup.elems.is_empty()
                            {
                                let out_gid_opt = ret_exprs.iter().find_map(|(_, re)| {
                                    let ExprKind::Call { callee, args } = &re.kind else {
                                        return None;
                                    };
                                    if args.len() != 1 {
                                        return None;
                                    }
                                    let ExprKind::Path { segs, .. } = &callee.kind else {
                                        return None;
                                    };
                                    if segs.last().map(String::as_str) != Some("Ready") {
                                        return None;
                                    }
                                    let ExprKind::Call {
                                        callee: ic,
                                        args: ia,
                                    } = &args[0].kind
                                    else {
                                        return None;
                                    };
                                    if ia.len() != 1 {
                                        return None;
                                    }
                                    let ExprKind::Path { segs: isegs, .. } = &ic.kind else {
                                        return None;
                                    };
                                    inner_bc
                                        .sema
                                        .resolve_generic_enum_variant_path(isegs, inner_bc.mod_id)
                                        .map(|(g, _)| g)
                                });
                                if let Some(out_gid) = out_gid_opt
                                    && inner_bc.sema.generic_types[out_gid.0 as usize]
                                        .generics
                                        .len()
                                        == ftup.elems.len()
                                {
                                    let mut out_args: Vec<super::generics::MonoArg> =
                                        Vec::with_capacity(ftup.elems.len());
                                    let mut all_ok = true;
                                    for &fk in &ftup.elems {
                                        let mut out_t = inner_bc.sema.resolve_assoc_type(
                                            fk,
                                            Some(fut_tid),
                                            "Output",
                                        );
                                        if out_t.is_none()
                                            && let TypeKind::Ref { inner, .. } =
                                                *inner_bc.sema.types.get(fk)
                                        {
                                            out_t = inner_bc.sema.resolve_assoc_type(
                                                inner,
                                                Some(fut_tid),
                                                "Output",
                                            );
                                        }
                                        if let Some(ot) = out_t {
                                            out_args.push(super::generics::MonoArg::Type(ot));
                                        } else {
                                            all_ok = false;
                                            break;
                                        }
                                    }
                                    if all_ok
                                        && let Ok(out_ty) =
                                            inner_bc.sema.instantiate_generic_type_mono(
                                                out_gid, out_args, tail.span,
                                            )
                                        && let Ok(poll_ty) =
                                            inner_bc.sema.instantiate_generic_type_mono(
                                                poll_gid,
                                                vec![super::generics::MonoArg::Type(out_ty)],
                                                tail.span,
                                            )
                                    {
                                        select_poll = Some(poll_ty);
                                    }
                                }
                            }
                        }
                        select_poll
                    }
                }
            });
            inner_bc.hint_env.truncate(mark);
            if let Some(pt) = pre_tail
                && pt != TY_NEVER
            {
                explicit_ret = Some(pt);
                inner_bc.ret_ty = pt;
                inner_bc.is_inferring_ret = false;
            }
        } else if explicit_ret.is_none()
            && let ExprKind::Match { scrutinee, arms } = &body.kind
            && expr_has_return(body)
        {
            let sty = inner_bc.quick_infer_expr_ty(scrutinee);
            for arm in arms {
                let mark = inner_bc.hint_env.len();
                if let Some(st) = sty {
                    inner_bc.push_pat_hint_bindings(&arm.pat, st, "");
                }
                let cand = match &arm.body.kind {
                    ExprKind::Block { block, .. } => {
                        let mut ret_cand = None;
                        for st in &block.stmts {
                            match &st.kind {
                                StmtKind::Let(__ls) => {
                                    let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                                    let bty = ty
                                        .as_ref()
                                        .filter(|te| !super::body::type_expr_has_infer(te))
                                        .and_then(|te| {
                                            inner_bc
                                                .sema
                                                .resolve_type(te, inner_bc.mod_id, inner_bc.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            init.as_ref()
                                                .and_then(|ie| inner_bc.quick_infer_expr_ty(ie))
                                        });
                                    if let Some(bt) = bty {
                                        inner_bc.push_pat_hint_bindings(pat, bt, "");
                                    }
                                }
                                StmtKind::Expr { expr, .. } if ret_cand.is_none() => {
                                    fn scan_ret_expr(
                                        bc: &mut BodyChecker<'_>,
                                        e: &Expr,
                                        f: &dyn Fn(&mut BodyChecker<'_>, &Expr) -> Option<TypeId>,
                                    ) -> Option<TypeId> {
                                        match &e.kind {
                                            ExprKind::Return { value: Some(v) } => f(bc, v),
                                            ExprKind::If { .. } | ExprKind::IfLet(_) => {
                                                let (then_blk, else_expr) = match &e.kind {
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => (then_blk.as_ref(), else_expr),
                                                    ExprKind::IfLet(il) => {
                                                        (&il.then_blk, &il.else_expr)
                                                    }
                                                    _ => unreachable!(),
                                                };
                                                then_blk
                                                    .stmts
                                                    .iter()
                                                    .find_map(|s| match &s.kind {
                                                        StmtKind::Expr { expr, .. } => {
                                                            scan_ret_expr(bc, expr, f)
                                                        }
                                                        _ => None,
                                                    })
                                                    .or_else(|| {
                                                        then_blk
                                                            .tail
                                                            .as_deref()
                                                            .and_then(|t| scan_ret_expr(bc, t, f))
                                                    })
                                                    .or_else(|| {
                                                        else_expr
                                                            .as_deref()
                                                            .and_then(|ee| scan_ret_expr(bc, ee, f))
                                                    })
                                            }
                                            ExprKind::Block { block, .. } => block
                                                .stmts
                                                .iter()
                                                .find_map(|s| match &s.kind {
                                                    StmtKind::Expr { expr, .. } => {
                                                        scan_ret_expr(bc, expr, f)
                                                    }
                                                    _ => None,
                                                })
                                                .or_else(|| {
                                                    block
                                                        .tail
                                                        .as_deref()
                                                        .and_then(|t| scan_ret_expr(bc, t, f))
                                                }),
                                            _ => None,
                                        }
                                    }
                                    // Also collect `let` bindings inside `if ... { let x = ...; return Some(...); }`
                                    if let ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } = &expr.kind
                                    {
                                        let m2 = inner_bc.hint_env.len();
                                        for s2 in &then_blk.stmts {
                                            if let StmtKind::Let(__ls) = &s2.kind
                                                && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                                            {
                                                let bty = ty
                                                    .as_ref()
                                                    .filter(|te| {
                                                        !super::body::type_expr_has_infer(te)
                                                    })
                                                    .and_then(|te| {
                                                        inner_bc
                                                            .sema
                                                            .resolve_type(
                                                                te,
                                                                inner_bc.mod_id,
                                                                inner_bc.self_ty,
                                                            )
                                                            .ok()
                                                    })
                                                    .or_else(|| {
                                                        init.as_ref().and_then(|ie| {
                                                            inner_bc.quick_infer_expr_ty(ie)
                                                        })
                                                    });
                                                if let Some(bt) = bty {
                                                    inner_bc.push_pat_hint_bindings(pat, bt, "");
                                                }
                                            } else if let StmtKind::Expr { expr: e2, .. } = &s2.kind
                                                && ret_cand.is_none()
                                            {
                                                ret_cand = scan_ret_expr(
                                                    &mut inner_bc,
                                                    e2,
                                                    &infer_tail_opt,
                                                );
                                            }
                                        }
                                        if ret_cand.is_none()
                                            && let Some(t2) = then_blk.tail.as_deref()
                                        {
                                            ret_cand =
                                                scan_ret_expr(&mut inner_bc, t2, &infer_tail_opt);
                                        }
                                        inner_bc.hint_env.truncate(m2);
                                        if ret_cand.is_none()
                                            && let Some(ee) = else_expr.as_deref()
                                        {
                                            ret_cand =
                                                scan_ret_expr(&mut inner_bc, ee, &infer_tail_opt);
                                        }
                                    } else {
                                        ret_cand =
                                            scan_ret_expr(&mut inner_bc, expr, &infer_tail_opt);
                                    }
                                }
                                _ => {}
                            }
                        }
                        ret_cand.or_else(|| {
                            block
                                .tail
                                .as_deref()
                                .and_then(|t| infer_tail_opt(&mut inner_bc, t))
                        })
                    }
                    _ => infer_tail_opt(&mut inner_bc, &arm.body),
                };
                inner_bc.hint_env.truncate(mark);
                if let Some(pt) = cand
                    && pt != TY_NEVER
                {
                    explicit_ret = Some(pt);
                    inner_bc.ret_ty = pt;
                    inner_bc.is_inferring_ret = false;
                    break;
                }
            }
        }

        // Check body expression. If return type wasn't explicitly specified, infer from body or `return`!
        let pre_body_locals_len = inner_bc.locals.len();
        #[cfg(feature = "std")]
        if std::env::var_os("BADC_TRACE_ERRORS").is_some()
            && inner_bc.sema.modules[inner_bc.mod_id]
                .path_prefix
                .contains("git_store")
            && let Some(rt) = explicit_ret
            && inner_bc.sema.types.type_name(rt) == "Option<()>"
        {
            eprintln!(
                "[BADC_TRACE_OPT_UNIT] closure in {} explicit_ret=Option<()> expected={:?} ecs={:?}",
                inner_bc.sema.modules[inner_bc.mod_id].path_prefix,
                expected.map(|t| inner_bc.sema.types.type_name(t)),
                self.expected_closure_sig
                    .as_ref()
                    .and_then(|(_, r)| r.map(|t| inner_bc.sema.types.type_name(t)))
            );
        }
        let pre_body_scopes = if explicit_ret.is_none() {
            Some(inner_bc.scopes.clone())
        } else {
            None
        };
        let pre_body_wl = inner_bc.sema.mono_worklist.len();
        let iter_item_hint = self.expected_closure_iter_item.take();
        let hbody = if explicit_ret.is_none()
            && let Some(item_ty) = iter_item_hint
        {
            inner_bc.check_iter_expr_with_item_hint(body, item_ty)?
        } else {
            inner_bc.check_expr(body, explicit_ret)?
        };
        let ret_ty = match explicit_ret {
            Some(rt) if !inner_bc.sema.types.is_unsized(rt) => rt,
            _ => inner_bc.inferred_ret.unwrap_or(if hbody.ty == TY_NEVER {
                inner_bc.provisional_try_ret.unwrap_or(TY_NEVER)
            } else {
                hbody.ty
            }),
        };
        let hbody = if explicit_ret.is_none()
            && inner_bc.rpit_needs_recheck
            && ret_ty != TY_NEVER
            && let Some(saved_scopes) = pre_body_scopes
        {
            inner_bc.sema.discard_mono_worklist_from(pre_body_wl);
            inner_bc.locals.truncate(pre_body_locals_len);
            inner_bc.scopes = saved_scopes;
            inner_bc.uninit_locals.clear();
            inner_bc.loops.clear();
            inner_bc.deferred_empty_vecs.clear();
            inner_bc.provisional_try_ret = None;
            inner_bc.provisional_result_ok = None;
            inner_bc.provisional_result_err = None;
            inner_bc.provisional_either_arm = None;
            inner_bc.rpit_needs_recheck = false;
            inner_bc.rechecking_deferred_block = true;
            inner_bc.is_inferring_ret = false;
            inner_bc.ret_ty = ret_ty;
            inner_bc.inferred_ret = Some(ret_ty);
            inner_bc.check_expr(body, Some(ret_ty))?
        } else {
            hbody
        };
        let mut hbody = inner_bc.coerce_expr(hbody, ret_ty)?;
        if inner_bc.provisional_try_ret.is_some() {
            patch_provisional_try_returns(&mut hbody, ret_ty, &inner_bc.sema.types);
        }
        if let Some((egid, prev_idx, _)) = inner_bc.provisional_either_arm
            && inner_bc
                .sema
                .mono_type_origin
                .get(&ret_ty)
                .is_some_and(|&(g, _)| g == egid)
            && let TypeKind::Enum(et) = inner_bc.sema.types.get(ret_ty).clone()
            && let Some(variant) = et.variants.get(prev_idx)
        {
            super::body::patch_provisional_either_expr(
                &mut hbody,
                ret_ty,
                prev_idx,
                variant.discriminant,
            );
        }

        let hir_block = HirBlock {
            stmts: param_stmts,
            tail: Some(Box::new(hbody)),
            ty: ret_ty,
            span: body.span,
        };
        let inner_locals = inner_bc.locals;

        // 6. Emit the synthetic closure function(s) into `self.sema`.
        let (call_fn, plain_fn) = if is_non_capturing {
            // Body lives in `plain_fn(p0, ...)` (so coercing to `fn(...)` has zero overhead),
            // and `call_fn(__env, p0, ...)` forwards directly to `plain_fn(p0, ...)`.
            let (pfid, plink) = if let Some((_, Some(pre_pfid))) = pre_rpit_closure {
                let plink = self.sema.fn_sigs[pre_pfid.0 as usize].link_name.clone();
                self.sema.fn_sigs[pre_pfid.0 as usize].ret = ret_ty;
                (pre_pfid, plink)
            } else {
                let pfid = FnId(self.sema.fn_sigs.len() as u32);
                let plink = format!("__rs_closure_fn_{}", pfid.0);
                self.sema.fn_sigs.push(FnSig {
                    name: format!("{env_name}_fn"),
                    link_name: plink.clone(),
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: true,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    self_param: None,
                    params: param_tys.clone(),
                    ret: ret_ty,
                    rpit_sig: None,
                    is_rpit: false,
                    needs_rpit_body: false,
                });
                (pfid, plink)
            };
            self.sema.completed_hir_fns.push(HirFn {
                id: pfid,
                name: format!("{env_name}_fn"),
                link_name: plink,
                is_exported: false,
                is_c_abi: false,
                is_inline: true,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                params: fn_params,
                ret: ret_ty,
                locals: inner_locals,
                body: hir_block,
                async_meta: None,
                file: self.file,
                span,
            });

            // Wrapper `call_fn(__env: &mut Env, p0, ...) -> ret` forwarding to `plain_fn`.
            let (cfid, clink) = if let Some((pre_cfid, _)) = pre_rpit_closure {
                let clink = self.sema.fn_sigs[pre_cfid.0 as usize].link_name.clone();
                self.sema.fn_sigs[pre_cfid.0 as usize].ret = ret_ty;
                (pre_cfid, clink)
            } else {
                let cfid = FnId(self.sema.fn_sigs.len() as u32);
                let clink = format!("__rs_closure_call_{}", cfid.0);
                let mut call_param_tys = Vec::with_capacity(param_tys.len() + 1);
                call_param_tys.push(call_env_param_ty);
                call_param_tys.extend_from_slice(&param_tys);
                self.sema.fn_sigs.push(FnSig {
                    name: env_name.clone(),
                    link_name: clink.clone(),
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: true,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    self_param: None,
                    params: call_param_tys,
                    ret: ret_ty,
                    rpit_sig: None,
                    is_rpit: false,
                    needs_rpit_body: false,
                });
                (cfid, clink)
            };
            let mut w_locals = Vec::with_capacity(param_tys.len() + 1);
            let mut w_params = Vec::with_capacity(param_tys.len() + 1);
            let env_lid = LocalId(0);
            w_locals.push(HirLocal {
                id: env_lid,
                name: String::from("__env"),
                ty: env_ptr_ty,
                is_mut: false,
                is_param: true,
                span,
            });
            w_params.push((env_lid, env_ptr_ty));
            let mut fwd_args = Vec::with_capacity(param_tys.len());
            for (i, &pty) in param_tys.iter().enumerate() {
                let lid = LocalId((i + 1) as u32);
                w_locals.push(HirLocal {
                    id: lid,
                    name: format!("__p{i}"),
                    ty: pty,
                    is_mut: false,
                    is_param: true,
                    span,
                });
                w_params.push((lid, pty));
                fwd_args.push(HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty: pty,
                    span,
                });
            }
            let fwd_call = HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: pfid,
                    args: fwd_args,
                },
                ty: ret_ty,
                span,
            };
            self.sema.completed_hir_fns.push(HirFn {
                id: cfid,
                name: env_name,
                link_name: clink,
                is_exported: false,
                is_c_abi: false,
                is_inline: true,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                params: w_params,
                ret: ret_ty,
                locals: w_locals,
                body: HirBlock {
                    stmts: Vec::new(),
                    tail: Some(Box::new(fwd_call)),
                    ty: ret_ty,
                    span,
                },
                async_meta: None,
                file: self.file,
                span,
            });
            (cfid, Some(pfid))
        } else {
            let (cfid, clink) = if let Some((pre_cfid, _)) = pre_rpit_closure {
                let clink = self.sema.fn_sigs[pre_cfid.0 as usize].link_name.clone();
                self.sema.fn_sigs[pre_cfid.0 as usize].ret = ret_ty;
                (pre_cfid, clink)
            } else {
                let cfid = FnId(self.sema.fn_sigs.len() as u32);
                let clink = format!("__rs_closure_call_{}", cfid.0);
                let mut call_param_tys = Vec::with_capacity(param_tys.len() + 1);
                call_param_tys.push(call_env_param_ty);
                call_param_tys.extend_from_slice(&param_tys);
                self.sema.fn_sigs.push(FnSig {
                    name: env_name.clone(),
                    link_name: clink.clone(),
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: true,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    self_param: None,
                    params: call_param_tys,
                    ret: ret_ty,
                    rpit_sig: None,
                    is_rpit: false,
                    needs_rpit_body: false,
                });
                (cfid, clink)
            };
            self.sema.completed_hir_fns.push(HirFn {
                id: cfid,
                name: env_name,
                link_name: clink,
                is_exported: false,
                is_c_abi: false,
                is_inline: true,
                is_always_inline: false,
                is_noinline: false,
                is_cold: false,
                params: fn_params,
                ret: ret_ty,
                locals: inner_locals,
                body: hir_block,
                async_meta: None,
                file: self.file,
                span,
            });
            (cfid, None)
        };

        self.sema.closures.insert(
            env_ty,
            ClosureInfo {
                env_ty,
                call_fn,
                plain_fn,
                params: param_tys,
                ret: ret_ty,
                consumes_env,
                wildcard_ref_param_mask,
            },
        );
        if !self.deferred_empty_vecs.is_empty() || self.is_inferring_ret {
            self.deferred_recheck_closures.insert(recheck_key, env_ty);
        }
        // Closures without `&mut` captures automatically implement `Clone`.
        if !capture_entries.iter().any(|cap| {
            (cap.by_ref && cap.ref_mut)
                || matches!(
                    self.sema.types.get(cap.inner_ty),
                    TypeKind::Ref { mutable: true, .. }
                )
        }) && let Some(core_mod) = self.sema.core_mod_id
            && let Some(clone_tid) = self.sema.core_trait_id("clone", "Clone")
        {
            let clone_fields: Vec<(String, Expr)> = capture_entries
                .iter()
                .map(|cap| {
                    let cname = &cap.env_field;
                    let field_expr = Expr {
                        kind: ExprKind::Field {
                            base: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![String::from("self")],
                                    args: PathArgs::EMPTY,
                                },
                                span: Span::DUMMY,
                            }),
                            field: FieldName::Named(cname.clone()),
                        },
                        span: Span::DUMMY,
                    };
                    let call = Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![
                                        String::new(),
                                        String::from("core"),
                                        String::from("clone"),
                                        String::from("Clone"),
                                        String::from("clone"),
                                    ],
                                    args: PathArgs::EMPTY,
                                },
                                span: Span::DUMMY,
                            }),
                            args: vec![Expr {
                                kind: ExprKind::Unary {
                                    op: UnaryOp::AddrOf,
                                    expr: Box::new(field_expr),
                                },
                                span: Span::DUMMY,
                            }],
                        },
                        span: Span::DUMMY,
                    };
                    (cname.clone(), call)
                })
                .collect();
            let clone_body = Block {
                stmts: Vec::new(),
                tail: Some(Box::new(Expr {
                    kind: ExprKind::StructLit(Box::new(StructLitExpr {
                        path: vec![String::from("Self")],
                        ty_args: Vec::new(),
                        fields: clone_fields,
                        base: None,
                    })),
                    span: Span::DUMMY,
                })),
                span: Span::DUMMY,
            };
            let clone_fn = FnDecl {
                name: String::from("clone"),
                generics: Vec::new(),
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: false,
                abi: None,
                params: vec![FnParam::SelfParam {
                    is_ref: true,
                    is_mut: false,
                    span: Span::DUMMY,
                }],
                is_variadic: false,
                ret: Some(TypeExpr {
                    kind: TypeExprKind::Path {
                        segs: vec![String::from("Self")],
                        args: ThinVec::new(),
                    },
                    span: Span::DUMMY,
                }),
                body: Some(alloc::rc::Rc::new(clone_body)),
                span: Span::DUMMY,
            };
            self.sema
                .trait_impls
                .push(super::generics::TraitImplTemplate {
                    mod_id: core_mod,
                    file: self.file,
                    trait_id: Some(clone_tid),
                    resolved_target: Some(env_ty),
                    block: alloc::rc::Rc::new(ImplBlock {
                        is_negative: false,
                        is_default: false,
                        generics: Vec::new(),
                        where_assoc_bounds: Vec::new(),
                        where_trait_bounds: Vec::new(),
                        trait_path: Some((
                            vec![
                                String::new(),
                                String::from("core"),
                                String::from("clone"),
                                String::from("Clone"),
                            ],
                            Vec::new(),
                        )),
                        target: TypeExpr {
                            kind: TypeExprKind::Path {
                                segs: vec![String::from("Self")],
                                args: ThinVec::new(),
                            },
                            span: Span::DUMMY,
                        },
                        items: vec![Item {
                            attrs: Vec::new(),
                            vis: Vis::Private,
                            kind: ItemKind::Fn(Box::new(clone_fn)),
                            span: Span::DUMMY,
                        }],
                        span: Span::DUMMY,
                    }),
                });
        }

        // 7. Construct the capture environment struct at the closure literal site.
        let mut init_fields = Vec::with_capacity(capture_entries.len());
        for (idx, cap) in capture_entries.iter().enumerate() {
            let access = self
                .emit_cap_source_access(&cap.var_name, &cap.src, cap.inner_ty, span)
                .expect("captured variable must exist");
            let val = if cap.by_ref {
                let rty = self.sema.types.intern_ref(cap.ref_mut, access.ty);
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: if cap.ref_mut {
                            UnaryOp::AddrOfMut
                        } else {
                            UnaryOp::AddrOf
                        },
                        expr: Box::new(access),
                    },
                    ty: rty,
                    span,
                }
            } else {
                access
            };
            init_fields.push((idx, val));
        }

        Ok(HirExpr {
            kind: HirExprKind::StructInit {
                fields: init_fields,
            },
            ty: env_ty,
            span,
        })
    }

    /// Lower a call expression whose callee evaluates to a closure (or `&closure` / `&mut closure`).
    pub(super) fn try_emit_closure_call(
        &mut self,
        mut hcallee: HirExpr,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let mut found_closure: Option<(ClosureInfo, bool)> = None;
        for _ in 0..8 {
            if let Some(ci) = self.sema.closures.get(&hcallee.ty).cloned() {
                found_closure = Some((ci, false));
                break;
            }
            if let TypeKind::Ref { inner, .. } = self.sema.types.get(hcallee.ty).clone() {
                if let Some(ci) = self.sema.closures.get(&inner).cloned() {
                    found_closure = Some((ci, true));
                    break;
                }
                if !self.sema.types.is_unsized(inner) {
                    hcallee = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(hcallee),
                        },
                        ty: inner,
                        span,
                    };
                    continue;
                }
                break;
            }
            if let Some(derefed) = self.try_deref_smart_ptr_value(hcallee.clone(), span)? {
                hcallee = derefed;
                continue;
            }
            break;
        }
        let Some((cinfo, already_ref)) = found_closure else {
            return Ok(None);
        };

        if args.len() != cinfo.params.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "closure expects {} argument(s), found {}",
                    cinfo.params.len(),
                    args.len()
                ),
            ));
        }

        let env_ptr_ty = self.sema.types.intern_ref(true, cinfo.env_ty);
        let mut checked_args = Vec::with_capacity(args.len());
        for (a, &pt) in args.iter().zip(cinfo.params.iter()) {
            let ha = self.check_expr(a, Some(pt))?;
            checked_args.push(self.coerce_expr(ha, pt)?);
        }

        if cinfo.consumes_env {
            let env_arg = if already_ref {
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hcallee),
                    },
                    ty: cinfo.env_ty,
                    span,
                }
            } else {
                hcallee
            };
            let mut full_args = Vec::with_capacity(checked_args.len() + 1);
            full_args.push(env_arg);
            full_args.extend(checked_args);
            return Ok(Some(HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: cinfo.call_fn,
                    args: full_args,
                },
                ty: cinfo.ret,
                span,
            }));
        }

        if already_ref {
            let env_arg = if hcallee.ty == env_ptr_ty {
                hcallee
            } else {
                HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(hcallee),
                    },
                    ty: env_ptr_ty,
                    span,
                }
            };
            let mut full_args = Vec::with_capacity(checked_args.len() + 1);
            full_args.push(env_arg);
            full_args.extend(checked_args);
            return Ok(Some(HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: cinfo.call_fn,
                    args: full_args,
                },
                ty: cinfo.ret,
                span,
            }));
        }

        if is_hir_lvalue(&hcallee) {
            let env_arg = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::AddrOfMut,
                    expr: Box::new(hcallee),
                },
                ty: env_ptr_ty,
                span,
            };
            let mut full_args = Vec::with_capacity(checked_args.len() + 1);
            full_args.push(env_arg);
            full_args.extend(checked_args);
            return Ok(Some(HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: cinfo.call_fn,
                    args: full_args,
                },
                ty: cinfo.ret,
                span,
            }));
        }

        // Materialize an rvalue closure (e.g. `(|x| x + 1)(41)` or `make_adder(5)(37)`)
        // into a temporary local so we can pass `&mut __closure_tmp`.
        let tmp_lid = self.alloc_local(
            String::from("__closure_tmp"),
            cinfo.env_ty,
            true,
            false,
            span,
        );
        let env_arg = HirExpr {
            kind: HirExprKind::Unary {
                op: UnaryOp::AddrOfMut,
                expr: Box::new(HirExpr {
                    kind: HirExprKind::Local(tmp_lid),
                    ty: cinfo.env_ty,
                    span,
                }),
            },
            ty: env_ptr_ty,
            span,
        };
        let mut full_args = Vec::with_capacity(checked_args.len() + 1);
        full_args.push(env_arg);
        full_args.extend(checked_args);
        let call = HirExpr {
            kind: HirExprKind::CallDirect {
                callee: cinfo.call_fn,
                args: full_args,
            },
            ty: cinfo.ret,
            span,
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: vec![HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: tmp_lid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: cinfo.env_ty,
                            span,
                        }),
                        init: Some(Box::new(hcallee)),
                        span,
                    }],
                    tail: Some(Box::new(call)),
                    ty: cinfo.ret,
                    span,
                }),
            },
            ty: cinfo.ret,
            span,
        }))
    }
}
