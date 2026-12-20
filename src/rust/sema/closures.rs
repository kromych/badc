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
                        GenericParam::Type {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } if name == pname => Some(fb.clone()),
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
                    } else {
                        self.sema.resolve_type(te, self.mod_id, self.self_ty)?
                    }
                } else {
                    self.sema.resolve_type(te, self.mod_id, self.self_ty)?
                }
            } else if let Some(&et) = exp_params.get(i) {
                if self.expected_closure_sig.is_some()
                    && (et == TY_I32 || et == TY_F64)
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
            } else if let PatKind::Ref { mutable, inner } = &cp.pat.kind
                && let PatKind::Ident {
                    name, subpat: None, ..
                } = &inner.kind
                && let Some(inferred) = self.scan_expr_for_var_hint(name, body)
            {
                self.sema.types.intern_ref(*mutable, inferred)
            } else if let PatKind::Struct { path, ty_args, .. } = &cp.pat.kind
                && let Some(sty) = if !ty_args.is_empty() {
                    let te = TypeExpr {
                        kind: TypeExprKind::Path {
                            segs: path.clone(),
                            args: ty_args.clone(),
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
                && let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                && segs.last().map(String::as_str) == Some("Ok")
                && ty_args.len() == 2
                && let GenericArg::Type(err_te) = &ty_args[1]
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
                        ExprKind::QualifiedPath { item, .. } => item == "from_residual",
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
                    ExprKind::Closure { .. } | ExprKind::Async { .. } => false,
                    ExprKind::Try(_) => true,
                    ExprKind::Return { value: Some(v) } => {
                        !matches!(&v.kind, ExprKind::Tuple(es) if es.is_empty())
                            && !is_from_residual_call(v)
                    }
                    ExprKind::Return { value: None } => false,
                    ExprKind::Block { block, .. }
                    | ExprKind::ConstBlock(block)
                    | ExprKind::Loop { body: block, .. } => block_has_value_return_or_try(block),
                    ExprKind::While { cond, body, .. } => {
                        expr_has_value_return_or_try(cond) || block_has_value_return_or_try(body)
                    }
                    ExprKind::WhileLet {
                        scrutinee, body, ..
                    } => {
                        expr_has_value_return_or_try(scrutinee)
                            || block_has_value_return_or_try(body)
                    }
                    ExprKind::For { iter, body, .. } => {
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
                    ExprKind::IfLet {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } => {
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
                    ExprKind::MethodCall { receiver, args, .. } => {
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
                    ExprKind::StructLit { fields, base, .. } => {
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
                    StmtKind::Let { init, else_blk, .. } => {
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
                ExprKind::For { .. } | ExprKind::While { .. } | ExprKind::WhileLet { .. }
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
        };

        let mut fn_params: Vec<(LocalId, TypeId)> = Vec::new();
        let call_env_param_ty = if consumes_env { env_ty } else { env_ptr_ty };
        // Pre-register a top-level RPIT closure's `env_ty`, `FnSig`, and `ClosureInfo`
        // before checking its body so mutually recursive RPIT combinators (e.g.
        // `fn anything() -> impl Parser { move |input| { ... anything() ... } }`)
        // observe the real closure type instead of the placeholder `()`.
        let pre_rpit_closure = if self.is_inferring_ret
            && self.scopes.len() <= 2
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
                        pat: hpat,
                        init: Some(HirExpr {
                            kind: HirExprKind::Local(lid),
                            ty: pty,
                            span: cp.span,
                        }),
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
                ExprKind::IfLet {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } => {
                    expr_has_return(scrutinee)
                        || block_has_return(then_blk)
                        || else_expr.as_deref().is_some_and(expr_has_return)
                }
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::While { body: block, .. }
                | ExprKind::WhileLet { body: block, .. }
                | ExprKind::For { body: block, .. } => block_has_return(block),
                ExprKind::Match { scrutinee, arms } => {
                    expr_has_return(scrutinee) || arms.iter().any(|a| expr_has_return(&a.body))
                }
                _ => false,
            }
        }
        fn block_has_return(b: &Block) -> bool {
            b.stmts.iter().any(|s| match &s.kind {
                StmtKind::Expr { expr, .. } => expr_has_return(expr),
                StmtKind::Let { init, else_blk, .. } => {
                    init.as_ref().is_some_and(expr_has_return)
                        || else_blk.as_ref().is_some_and(block_has_return)
                }
                StmtKind::Item(_) => false,
            }) || b.tail.as_deref().is_some_and(expr_has_return)
        }
        let mut explicit_ret = explicit_ret;
        let infer_tail_opt =
            |ibc: &mut BodyChecker<'_>, e: &Expr| -> Option<TypeId> {
                ibc.quick_infer_expr_ty(e)
                .filter(|&t| t != TY_NEVER)
                .or_else(|| {
                if let ExprKind::Call { callee, args } = &e.kind
                    && args.len() == 1
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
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
                            ExprKind::MethodCall {
                                receiver,
                                method,
                                args,
                                ty_args,
                            } if method == "into" && args.is_empty() && ty_args.is_empty() => {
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
                            && let ExprKind::QualifiedPath {
                                self_ty: qself,
                                trait_path: None,
                                item,
                                ..
                            } = &callee.kind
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
                                let ot =
                                    ibc.sema.resolve_type(ok_te, ibc.mod_id, ibc.self_ty).ok()?;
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
                    ExprKind::If { .. } | ExprKind::IfLet { .. } | ExprKind::Match { .. }
                ))
        {
            let mark = inner_bc.hint_env.len();
            for (st_idx, st) in block.stmts.iter().enumerate() {
                if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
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
                        ExprKind::IfLet {
                            pat,
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            collect_return_exprs(scrutinee, ctx, out);
                            collect_block_returns(then_blk, Some((scrutinee.as_ref(), pat)), out);
                            if let Some(ee) = else_expr {
                                collect_return_exprs(ee, ctx, out);
                            }
                        }
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. }
                        | ExprKind::While { body: block, .. }
                        | ExprKind::WhileLet { body: block, .. }
                        | ExprKind::For { body: block, .. } => {
                            collect_block_returns(block, ctx, out)
                        }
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
                            StmtKind::Let { init, else_blk, .. } => {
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
                        }
                        | ExprKind::IfLet {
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
                            StmtKind::Let {
                                pat,
                                init: Some(ie),
                                ..
                            } => {
                                if let ExprKind::Try(inner) = &ie.kind {
                                    if let ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args: margs,
                                        ..
                                    } = &inner.kind
                                        && method == "map_err"
                                        && margs.len() == 1
                                        && matches!(
                                            &margs[0].kind,
                                            ExprKind::Path {
                                                segs,
                                                parent_ty_args,
                                                ty_args,
                                            } if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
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
                                ExprKind::While { body: wb, .. }
                                | ExprKind::Loop { body: wb, .. }
                                | ExprKind::Block { block: wb, .. } => {
                                    push_block_lets(ibc, wb, map_err_nested_err);
                                }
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
                for &(ctx, re) in &ret_exprs {
                    let mut cur_re = re;
                    let mut in_some = false;
                    if let ExprKind::Call { callee, args } = &cur_re.kind
                        && args.len() == 1
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && segs.last().map(String::as_str) == Some("Some")
                    {
                        cur_re = &args[0];
                        in_some = true;
                    }
                    if let ExprKind::Call { callee, args } = &cur_re.kind
                        && args.len() == 1
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                    {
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
                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                        if parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && segs.last().map(String::as_str) == Some("None")
                                );
                                if !is_bare_none {
                                    ok_ty = inner_bc.quick_infer_expr_ty(&args[0]);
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
                                        ExprKind::Path {
                                            segs: isegs,
                                            parent_ty_args: ipta,
                                            ty_args: ita,
                                        } if ipta.is_empty()
                                            && ita.is_empty()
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
                            ExprKind::IfLet {
                                scrutinee,
                                then_blk,
                                else_expr,
                                ..
                            } => find_try_err_in_expr(ibc, scrutinee)
                                .or_else(|| find_try_err_in_block(ibc, then_blk))
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| find_try_err_in_expr(ibc, ee))
                                }),
                            ExprKind::MethodCall { receiver, args, .. } => {
                                find_try_err_in_expr(ibc, receiver).or_else(|| {
                                    args.iter().find_map(|a| find_try_err_in_expr(ibc, a))
                                })
                            }
                            ExprKind::Call { callee, args } => find_try_err_in_expr(ibc, callee)
                                .or_else(|| args.iter().find_map(|a| find_try_err_in_expr(ibc, a))),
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
                                StmtKind::Let { init, else_blk, .. } => {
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
                    } else {
                        res_ty
                    }
                } else {
                    if !wrap_option && let Some(ot) = ok_ty {
                        inner_bc.provisional_result_ok = Some(ot);
                    }
                    if let Some(et) = err_ty {
                        inner_bc.provisional_result_err = Some(et);
                    }
                    fn peel_some(e: &Expr) -> (&Expr, bool) {
                        if let ExprKind::Call { callee, args } = &e.kind
                            && args.len() == 1
                            && let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &callee.kind
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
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
                                    && let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &callee.kind
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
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
                                StmtKind::Let { pat, ty, init, .. } => {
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
                                                }),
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
                                            if let StmtKind::Let { pat, ty, init, .. } = &s2.kind {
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
        let pre_body_scopes = if explicit_ret.is_none() {
            Some(inner_bc.scopes.clone())
        } else {
            None
        };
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
                                    parent_ty_args: Vec::new(),
                                    ty_args: Vec::new(),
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
                                    parent_ty_args: Vec::new(),
                                    ty_args: Vec::new(),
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
                    kind: ExprKind::StructLit {
                        path: vec![String::from("Self")],
                        ty_args: Vec::new(),
                        fields: clone_fields,
                        base: None,
                    },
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
                        args: Vec::new(),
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
                                args: Vec::new(),
                            },
                            span: Span::DUMMY,
                        },
                        items: vec![Item {
                            attrs: Vec::new(),
                            vis: Vis::Private,
                            kind: ItemKind::Fn(clone_fn),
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
                block: HirBlock {
                    stmts: vec![HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: tmp_lid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: cinfo.env_ty,
                            span,
                        },
                        init: Some(hcallee),
                        span,
                    }],
                    tail: Some(Box::new(call)),
                    ty: cinfo.ret,
                    span,
                },
            },
            ty: cinfo.ret,
            span,
        }))
    }

    fn record_capture(
        &self,
        name: &str,
        mode: u8,
        bound: &[BTreeSet<String>],
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
    ) {
        if bound.iter().rev().any(|s| s.contains(name)) {
            return;
        }
        if !self.has_capturable_var(name) {
            return;
        }
        if let Some(&idx) = indices.get(name) {
            if mode > out[idx].1 {
                out[idx].1 = mode;
            }
        } else {
            let idx = out.len();
            out.push((String::from(name), mode));
            indices.insert(String::from(name), idx);
        }
    }

    fn field_chain_ty(&self, var: &str, fields: &[String]) -> Option<TypeId> {
        let (mut ty, rest) = if let Some(vty) = self.capturable_var_ty(var) {
            (vty, fields)
        } else if let Some((first, tail)) = fields.split_first()
            && self.lookup_local(var).is_none()
            && let Some(fty) = self.capturable_field_ty(var, first)
        {
            (fty, tail)
        } else {
            return None;
        };
        for fname in rest {
            match self.sema.types.get(ty) {
                TypeKind::Struct(st) => {
                    let fi = st.fields.iter().find(|f| f.name == *fname)?;
                    ty = fi.ty;
                }
                TypeKind::Tuple(tt) => {
                    let idx: usize = fname.parse().ok()?;
                    ty = *tt.elems.get(idx)?;
                }
                _ => return None,
            }
        }
        Some(ty)
    }

    fn record_field_mode(
        bound: &[BTreeSet<String>],
        var: &str,
        field: &str,
        mode: u8,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        if bound.iter().any(|s| s.contains(var)) {
            return;
        }
        field_modes
            .entry((String::from(var), String::from(field)))
            .and_modify(|m| {
                if mode > *m {
                    *m = mode;
                }
            })
            .or_insert(mode);
    }

    fn record_move_expr_capture(
        &mut self,
        expr: &Expr,
        bound: &[BTreeSet<String>],
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        if let Some(vname) = bare_ident_expr(expr) {
            self.record_capture(vname, 2, bound, out, indices);
        } else if let Some((vname, chain)) = field_chain_expr(expr)
            && !bound.iter().any(|s| s.contains(vname))
            && let Some(leaf_ty) = self.field_chain_ty(vname, &chain)
            && self.sema.type_is_non_copy_for_capture(leaf_ty)
        {
            self.record_capture(vname, 2, bound, out, indices);
            Self::record_field_mode(bound, vname, &chain[0], 2, field_modes);
        }
    }

    fn record_mut_place_capture(
        &self,
        expr: &Expr,
        bound: &[BTreeSet<String>],
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        if let Some(root) = root_place_ident(expr) {
            self.record_capture(root, 1, bound, out, indices);
        }
        if let Some((vname, first_field)) = root_var_and_first_field(expr) {
            Self::record_field_mode(bound, vname, &first_field, 1, field_modes);
        }
    }

    fn scan_block_captures(
        &mut self,
        blk: &Block,
        bound: &mut Vec<BTreeSet<String>>,
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        bound.push(BTreeSet::new());
        for st in &blk.stmts {
            match &st.kind {
                StmtKind::Let {
                    pat,
                    init,
                    else_blk,
                    ..
                } => {
                    if let Some(ie) = init {
                        if self.pat_moves_non_copy(pat, ie) {
                            self.record_move_expr_capture(ie, bound, out, indices, field_modes);
                        }
                        self.scan_expr_captures(ie, bound, out, indices, field_modes);
                    }
                    if let Some(eb) = else_blk {
                        self.scan_block_captures(eb, bound, out, indices, field_modes);
                    }
                    collect_pat_bindings(pat, bound.last_mut().unwrap());
                }
                StmtKind::Expr { expr, .. } => {
                    self.scan_expr_captures(expr, bound, out, indices, field_modes);
                }
                StmtKind::Item(_) => {}
            }
        }
        if let Some(tail) = &blk.tail {
            self.scan_value_expr_captures(tail, bound, out, indices, field_modes);
        }
        bound.pop();
    }

    pub(super) fn scan_value_expr_captures(
        &mut self,
        expr: &Expr,
        bound: &mut Vec<BTreeSet<String>>,
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        self.record_move_expr_capture(expr, bound, out, indices, field_modes);
        self.scan_expr_captures(expr, bound, out, indices, field_modes);
    }

    fn method_takes_self_by_val(&mut self, ty: TypeId, method: &str) -> bool {
        fn param_is_val_self(p: &FnParam) -> bool {
            match p {
                FnParam::SelfParam { is_ref, .. } => !*is_ref,
                FnParam::Typed { pat, ty, .. } => {
                    matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                        && !matches!(ty.kind, TypeExprKind::Ref { .. })
                }
            }
        }
        fn param_is_typed_val_self(p: &FnParam) -> bool {
            matches!(
                p,
                FnParam::Typed { pat, ty, .. }
                    if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                        && !matches!(ty.kind, TypeExprKind::Ref { .. })
            )
        }
        if matches!(self.sema.types.get(ty), TypeKind::Ref { .. }) {
            return false;
        }
        if let Some(fid) = self.sema.get_inherent_method(ty, method) {
            return matches!(
                self.sema.fn_sigs[fid.0 as usize].self_param,
                Some((false, _))
            );
        }
        if let Some((_, _, fdecl, _, _, _)) = self.sema.find_generic_impl_method(ty, method) {
            return fdecl.params.first().is_some_and(param_is_val_self);
        }
        if matches!(self.sema.types.get(ty), TypeKind::Array { .. })
            && matches!(method, "into_iter" | "map")
        {
            return true;
        }
        // Inherent methods along the Deref / unsizing chain beat trait methods on `ty`.
        // Only `Box<T>` can move out of its inner value via plain `self`; arbitrary-self
        // receivers (`self: Box<Self>`, `self: Arc<Self>`) consume the outer smart pointer.
        let mut cur = ty;
        let mut via_box_only = true;
        for _ in 0..5 {
            let next = if let Some(box_in) = self.sema.box_inner_ty(cur) {
                Some(box_in)
            } else if let Some(rc_in) = self.sema.rc_inner_ty(cur) {
                via_box_only = false;
                Some(rc_in)
            } else if let Some(elem) = self.sema.vec_elem_ty(cur) {
                via_box_only = false;
                Some(self.sema.types.intern_slice(elem))
            } else if let TypeKind::Array { elem, .. } = self.sema.types.get(cur).clone() {
                via_box_only = false;
                Some(self.sema.types.intern_slice(elem))
            } else if self.sema.is_string_ty(cur) {
                via_box_only = false;
                Some(TY_STR)
            } else if let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                && let Some(target) = self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                && target != cur
            {
                via_box_only = false;
                Some(target)
            } else {
                None
            };
            let Some(mut dty) = next else {
                break;
            };
            while let TypeKind::Ref { inner, .. } = self.sema.types.get(dty).clone() {
                via_box_only = false;
                dty = inner;
            }
            if let Some(fid) = self.sema.get_inherent_method(dty, method) {
                let sig = &self.sema.fn_sigs[fid.0 as usize];
                if sig.self_param.is_none() && sig.params.first() == Some(&ty) {
                    return true;
                }
                return via_box_only && matches!(sig.self_param, Some((false, _)));
            }
            if let Some((_, _, fdecl, _, _, _)) = self.sema.find_generic_impl_method(dty, method) {
                let first = fdecl.params.first();
                if first.is_some_and(param_is_typed_val_self) {
                    return true;
                }
                return via_box_only && first.is_some_and(param_is_val_self);
            }
            if let TypeKind::DynTrait(dt) = self.sema.types.get(dty).clone()
                && let Some(tr) = self.sema.traits.get(dt.trait_id)
                && let Some(f) = tr.decl.items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == method => Some(f),
                    _ => None,
                })
            {
                let first = f.params.first();
                if first.is_some_and(param_is_typed_val_self) {
                    return true;
                }
                return via_box_only && first.is_some_and(param_is_val_self);
            }
            if matches!(self.sema.types.get(dty), TypeKind::Slice(_) | TypeKind::Str) {
                let sub = if matches!(self.sema.types.get(dty), TypeKind::Str) {
                    "str"
                } else {
                    "slice"
                };
                let is_builtin = (!method.starts_with("from_")
                    && self
                        .sema
                        .core_mod_id
                        .and_then(|cm| self.sema.modules[cm].submodules.get(sub).copied())
                        .is_some_and(|sm| {
                            self.sema.modules[sm].fns.contains_key(method)
                                || self.sema.modules[sm].generic_fns.contains_key(method)
                        }))
                    || matches!(
                        method,
                        "len"
                            | "is_empty"
                            | "as_ptr"
                            | "as_mut_ptr"
                            | "as_bytes"
                            | "as_bytes_mut"
                            | "to_vec"
                            | "to_string"
                            | "to_owned"
                            | "join"
                            | "repeat"
                            | "concat"
                    );
                if is_builtin {
                    return false;
                }
            }
            cur = dty;
        }
        if method == "into" {
            return true;
        }
        if let Some((_, _, fdecl, _, _, _)) =
            self.sema
                .find_trait_impl_method_ex(ty, method, None, &[], true)
        {
            return fdecl.params.first().is_some_and(param_is_val_self);
        }
        if let Some(box_in) = self.sema.box_inner_ty(ty)
            && !matches!(self.sema.types.get(box_in), TypeKind::Ref { .. })
            && let Some((_, _, fdecl, _, _, _)) =
                self.sema
                    .find_trait_impl_method_ex(box_in, method, None, &[], false)
        {
            return fdecl.params.first().is_some_and(param_is_val_self);
        }
        false
    }

    fn scan_expr_captures(
        &mut self,
        expr: &Expr,
        bound: &mut Vec<BTreeSet<String>>,
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        match &expr.kind {
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } => {
                if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() {
                    self.record_capture(&segs[0], 0, bound, out, indices);
                }
            }
            ExprKind::QualifiedPath { .. } => {}
            ExprKind::Block { block, .. }
            | ExprKind::Loop { body: block, .. }
            | ExprKind::TryBlock { body: block, .. } => {
                self.scan_block_captures(block, bound, out, indices, field_modes);
            }
            ExprKind::ConstBlock(_) => {}
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                bound.push(BTreeSet::new());
                self.scan_expr_captures(cond, bound, out, indices, field_modes);
                self.scan_block_captures(then_blk, bound, out, indices, field_modes);
                bound.pop();
                if let Some(ee) = else_expr {
                    self.scan_expr_captures(ee, bound, out, indices, field_modes);
                }
            }
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                if self.pat_moves_non_copy(pat, scrutinee) {
                    self.record_move_expr_capture(scrutinee, bound, out, indices, field_modes);
                }
                self.scan_expr_captures(scrutinee, bound, out, indices, field_modes);
                bound.push(BTreeSet::new());
                collect_pat_bindings(pat, bound.last_mut().unwrap());
                self.scan_block_captures(then_blk, bound, out, indices, field_modes);
                bound.pop();
                if let Some(ee) = else_expr {
                    self.scan_expr_captures(ee, bound, out, indices, field_modes);
                }
            }
            ExprKind::Let { pat, scrutinee } => {
                if self.pat_moves_non_copy(pat, scrutinee) {
                    self.record_move_expr_capture(scrutinee, bound, out, indices, field_modes);
                }
                self.scan_expr_captures(scrutinee, bound, out, indices, field_modes);
                if let Some(top) = bound.last_mut() {
                    collect_pat_bindings(pat, top);
                }
            }
            ExprKind::While { cond, body, .. } => {
                bound.push(BTreeSet::new());
                self.scan_expr_captures(cond, bound, out, indices, field_modes);
                self.scan_block_captures(body, bound, out, indices, field_modes);
                bound.pop();
            }
            ExprKind::WhileLet {
                pat,
                scrutinee,
                body,
                ..
            } => {
                self.scan_expr_captures(scrutinee, bound, out, indices, field_modes);
                bound.push(BTreeSet::new());
                collect_pat_bindings(pat, bound.last_mut().unwrap());
                self.scan_block_captures(body, bound, out, indices, field_modes);
                bound.pop();
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                self.record_move_expr_capture(iter, bound, out, indices, field_modes);
                self.scan_expr_captures(iter, bound, out, indices, field_modes);
                bound.push(BTreeSet::new());
                collect_pat_bindings(pat, bound.last_mut().unwrap());
                self.scan_block_captures(body, bound, out, indices, field_modes);
                bound.pop();
            }
            ExprKind::Match { scrutinee, arms } => {
                if arms
                    .iter()
                    .any(|a| self.pat_moves_non_copy(&a.pat, scrutinee))
                {
                    self.record_move_expr_capture(scrutinee, bound, out, indices, field_modes);
                }
                self.scan_expr_captures(scrutinee, bound, out, indices, field_modes);
                for arm in arms {
                    bound.push(BTreeSet::new());
                    collect_pat_bindings(&arm.pat, bound.last_mut().unwrap());
                    if let Some(g) = &arm.guard {
                        self.scan_expr_captures(g, bound, out, indices, field_modes);
                    }
                    self.scan_value_expr_captures(&arm.body, bound, out, indices, field_modes);
                    bound.pop();
                }
            }
            ExprKind::Break { value, .. } | ExprKind::Return { value } => {
                if let Some(v) = value {
                    self.record_move_expr_capture(v, bound, out, indices, field_modes);
                    self.scan_expr_captures(v, bound, out, indices, field_modes);
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                if *op == UnaryOp::AddrOfMut {
                    self.record_mut_place_capture(inner, bound, out, indices, field_modes);
                }
                self.scan_expr_captures(inner, bound, out, indices, field_modes);
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.scan_expr_captures(lhs, bound, out, indices, field_modes);
                self.scan_expr_captures(rhs, bound, out, indices, field_modes);
            }
            ExprKind::Assign { lhs, rhs } | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                self.record_mut_place_capture(lhs, bound, out, indices, field_modes);
                self.record_move_expr_capture(rhs, bound, out, indices, field_modes);
                self.scan_expr_captures(lhs, bound, out, indices, field_modes);
                self.scan_expr_captures(rhs, bound, out, indices, field_modes);
            }
            ExprKind::Cast { expr: inner, .. } => {
                self.scan_expr_captures(inner, bound, out, indices, field_modes);
            }
            ExprKind::Field { base: inner, field } => {
                if matches!(field, FieldName::Named(n) if n == "await") {
                    self.record_move_expr_capture(inner, bound, out, indices, field_modes);
                } else if let Some(fname) = field_name_key(field)
                    && let Some(vname) = bare_ident_expr(inner)
                    && !bound.iter().any(|s| s.contains(vname))
                    && (self.has_capturable_var(vname)
                        || (self.lookup_local(vname).is_none()
                            && self.has_capturable_field(vname, &fname)))
                {
                    Self::record_field_mode(bound, vname, &fname, 0, field_modes);
                }
                self.scan_expr_captures(inner, bound, out, indices, field_modes);
            }
            ExprKind::Try(inner) => {
                self.record_move_expr_capture(inner, bound, out, indices, field_modes);
                self.scan_expr_captures(inner, bound, out, indices, field_modes);
            }
            ExprKind::Call { callee, args } => {
                if let Some(root) = root_place_ident(callee)
                    && let Some(cty) = self.capturable_var_ty(root)
                    && let Some(ci) = self.sema.closures.get(&cty)
                {
                    let mode = if ci.consumes_env { 2 } else { 1 };
                    self.record_capture(root, mode, bound, out, indices);
                } else if let Some((vname, chain)) = field_chain_expr(callee)
                    && !bound.iter().any(|s| s.contains(vname))
                    && let Some(cty) = self.field_chain_ty(vname, &chain)
                    && let Some(ci) = self.sema.closures.get(&cty)
                {
                    let mode = if ci.consumes_env { 2 } else { 1 };
                    self.record_capture(vname, mode, bound, out, indices);
                    Self::record_field_mode(bound, vname, &chain[0], mode, field_modes);
                }
                self.scan_expr_captures(callee, bound, out, indices, field_modes);
                for a in args {
                    self.record_move_expr_capture(a, bound, out, indices, field_modes);
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                if let Some(vname) = bare_ident_expr(receiver)
                    && let Some(rty) = self.capturable_var_ty(vname)
                    && self.method_takes_self_by_val(rty, method)
                {
                    self.record_capture(vname, 2, bound, out, indices);
                } else if let Some((vname, chain)) = field_chain_expr(receiver)
                    && !bound.iter().any(|s| s.contains(vname))
                    && let Some(rty) = self.field_chain_ty(vname, &chain)
                    && self.method_takes_self_by_val(rty, method)
                    && self.sema.type_is_non_copy_for_capture(rty)
                {
                    self.record_capture(vname, 2, bound, out, indices);
                    Self::record_field_mode(bound, vname, &chain[0], 2, field_modes);
                } else if let Some(root) = root_place_ident(receiver)
                    && self.is_capturable_var_mut(root)
                {
                    self.record_mut_place_capture(receiver, bound, out, indices, field_modes);
                } else if let Some((vname, first_field)) = root_var_and_first_field(receiver)
                    && self.lookup_local(vname).is_none()
                    && self.is_capturable_field_mut(vname, &first_field)
                {
                    Self::record_field_mode(bound, vname, &first_field, 1, field_modes);
                }
                self.scan_expr_captures(receiver, bound, out, indices, field_modes);
                for a in args {
                    self.record_move_expr_capture(a, bound, out, indices, field_modes);
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::Index { base, index } => {
                self.scan_expr_captures(base, bound, out, indices, field_modes);
                self.scan_expr_captures(index, bound, out, indices, field_modes);
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    self.record_move_expr_capture(e, bound, out, indices, field_modes);
                    self.scan_expr_captures(e, bound, out, indices, field_modes);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.scan_expr_captures(value, bound, out, indices, field_modes);
                self.scan_expr_captures(count, bound, out, indices, field_modes);
            }
            ExprKind::StructLit { fields, base, .. } => {
                for (_, fe) in fields {
                    self.record_move_expr_capture(fe, bound, out, indices, field_modes);
                    self.scan_expr_captures(fe, bound, out, indices, field_modes);
                }
                if let Some(b) = base {
                    self.scan_expr_captures(b, bound, out, indices, field_modes);
                }
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(s) = start {
                    self.scan_expr_captures(s, bound, out, indices, field_modes);
                }
                if let Some(e) = end {
                    self.scan_expr_captures(e, bound, out, indices, field_modes);
                }
            }
            ExprKind::FormatPrint { args, .. } | ExprKind::Panic { args, .. } => {
                for a in args {
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::FormatWrite { target, args, .. } => {
                if let Some(root) = root_place_ident(target)
                    && self.is_capturable_var_mut(root)
                {
                    self.record_mut_place_capture(target, bound, out, indices, field_modes);
                } else if let Some((vname, first_field)) = root_var_and_first_field(target)
                    && self.lookup_local(vname).is_none()
                    && self.is_capturable_field_mut(vname, &first_field)
                {
                    Self::record_field_mode(bound, vname, &first_field, 1, field_modes);
                }
                self.scan_expr_captures(target, bound, out, indices, field_modes);
                for a in args {
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::AssertEq { lhs, rhs, .. } => {
                self.scan_expr_captures(lhs, bound, out, indices, field_modes);
                self.scan_expr_captures(rhs, bound, out, indices, field_modes);
            }
            ExprKind::Closure {
                is_move: inner_move,
                params: cparams,
                body: cbody,
                ..
            } => {
                bound.push(BTreeSet::new());
                for cp in cparams {
                    collect_pat_bindings(&cp.pat, bound.last_mut().unwrap());
                }
                if *inner_move {
                    let mut inner_out = Vec::new();
                    let mut inner_idx = BTreeMap::new();
                    let mut inner_fmodes = BTreeMap::new();
                    self.scan_value_expr_captures(
                        cbody,
                        bound,
                        &mut inner_out,
                        &mut inner_idx,
                        &mut inner_fmodes,
                    );
                    for (vname, _) in inner_out {
                        self.record_capture(&vname, 2, bound, out, indices);
                    }
                    for ((vname, fname), _) in inner_fmodes {
                        Self::record_field_mode(bound, &vname, &fname, 2, field_modes);
                    }
                } else {
                    self.scan_value_expr_captures(cbody, bound, out, indices, field_modes);
                }
                bound.pop();
            }
            ExprKind::Async {
                is_move: inner_move,
                body: ablk,
                ..
            } => {
                let ablk_expr = Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: ablk.clone(),
                    },
                    span: ablk.span,
                };
                if *inner_move {
                    let mut inner_out = Vec::new();
                    let mut inner_idx = BTreeMap::new();
                    let mut inner_fmodes = BTreeMap::new();
                    self.scan_value_expr_captures(
                        &ablk_expr,
                        bound,
                        &mut inner_out,
                        &mut inner_idx,
                        &mut inner_fmodes,
                    );
                    for (vname, _) in inner_out {
                        self.record_capture(&vname, 2, bound, out, indices);
                    }
                    for ((vname, fname), _) in inner_fmodes {
                        Self::record_field_mode(bound, &vname, &fname, 2, field_modes);
                    }
                } else {
                    self.scan_value_expr_captures(&ablk_expr, bound, out, indices, field_modes);
                }
            }
            ExprKind::InlineAsm { operands, .. } => {
                for op in operands {
                    match &op.kind {
                        AsmOperandKind::In { expr, .. } | AsmOperandKind::Const(expr) => {
                            self.scan_value_expr_captures(expr, bound, out, indices, field_modes);
                        }
                        AsmOperandKind::Out { expr: Some(e), .. } => {
                            self.record_mut_place_capture(e, bound, out, indices, field_modes);
                            self.scan_expr_captures(e, bound, out, indices, field_modes);
                        }
                        AsmOperandKind::Out { expr: None, .. } => {}
                        AsmOperandKind::InOut {
                            in_expr,
                            out_expr,
                            is_split,
                            ..
                        } => {
                            if *is_split {
                                self.scan_value_expr_captures(
                                    in_expr,
                                    bound,
                                    out,
                                    indices,
                                    field_modes,
                                );
                                if let Some(oe) = out_expr {
                                    self.record_mut_place_capture(
                                        oe,
                                        bound,
                                        out,
                                        indices,
                                        field_modes,
                                    );
                                    self.scan_expr_captures(oe, bound, out, indices, field_modes);
                                }
                            } else {
                                self.record_mut_place_capture(
                                    in_expr,
                                    bound,
                                    out,
                                    indices,
                                    field_modes,
                                );
                                self.scan_expr_captures(in_expr, bound, out, indices, field_modes);
                            }
                        }
                        AsmOperandKind::Sym { .. } => {}
                        AsmOperandKind::Label(blk) => {
                            let mut inner_bound = bound.clone();
                            self.scan_block_captures(
                                blk,
                                &mut inner_bound,
                                out,
                                indices,
                                field_modes,
                            );
                        }
                    }
                }
            }
            ExprKind::IntLit { .. }
            | ExprKind::FloatLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::ByteLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::ByteStrLit(_)
            | ExprKind::CStrLit(_)
            | ExprKind::OffsetOf { .. }
            | ExprKind::Continue { .. }
            | ExprKind::NakedAsm { .. } => {}
        }
    }
}

pub(super) fn field_name_key(field: &FieldName) -> Option<String> {
    match field {
        FieldName::Named(n) if n != "await" => Some(n.clone()),
        FieldName::Named(_) => None,
        FieldName::Index(i) => Some(i.to_string()),
    }
}

fn field_chain_expr(expr: &Expr) -> Option<(&str, Vec<String>)> {
    let mut fields = Vec::new();
    let mut cur = expr;
    while let ExprKind::Field { base, field } = &cur.kind {
        let fname = field_name_key(field)?;
        fields.push(fname);
        cur = base;
    }
    if fields.is_empty() {
        return None;
    }
    let vname = bare_ident_expr(cur)?;
    fields.reverse();
    Some((vname, fields))
}

fn root_var_and_first_field(expr: &Expr) -> Option<(&str, String)> {
    let mut cur = expr;
    loop {
        match &cur.kind {
            ExprKind::Field { base, field } => {
                if let Some(fname) = field_name_key(field)
                    && let Some(vname) = bare_ident_expr(base)
                {
                    return Some((vname, fname));
                }
                cur = base;
            }
            ExprKind::Index { base, .. } => cur = base,
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => cur = inner,
            _ => return None,
        }
    }
}

fn bare_ident_expr(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() => {
            Some(segs[0].as_str())
        }
        _ => None,
    }
}

impl<'a> BodyChecker<'a> {
    fn pat_moves_non_copy(&mut self, pat: &Pat, scrutinee: &Expr) -> bool {
        if !pat_moves_value(pat) {
            return false;
        }
        let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &scrutinee.kind
        else {
            return true;
        };
        if segs.len() != 1 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
            return true;
        }
        let Some((_, ty)) = self.lookup_local(&segs[0]) else {
            return true;
        };
        self.pat_moves_non_copy_ty(pat, ty)
    }

    fn pat_moves_non_copy_ty(&mut self, pat: &Pat, ty: TypeId) -> bool {
        if !self.sema.type_is_non_copy_for_capture(ty) {
            return false;
        }
        if !matches!(pat.kind, PatKind::Ref { .. })
            && matches!(self.sema.types.get(ty), TypeKind::Ref { .. })
        {
            return false;
        }
        match &pat.kind {
            PatKind::Ident { by_ref, subpat, .. } => {
                !*by_ref
                    || subpat
                        .as_deref()
                        .is_some_and(|sp| self.pat_moves_non_copy_ty(sp, ty))
            }
            PatKind::TupleStruct {
                path,
                elems,
                rest_pos,
            } => {
                match self.sema.types.get(ty).clone() {
                    TypeKind::Enum(et) => {
                        if let Some(vname) = path.last()
                            && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                        {
                            let nf = v.fields.len();
                            return elems.iter().enumerate().any(|(i, p)| {
                                let fi = match rest_pos {
                                    Some(rp) if i >= *rp => nf.saturating_sub(elems.len() - i),
                                    _ => i,
                                };
                                v.fields.get(fi).map_or_else(
                                    || pat_moves_value(p),
                                    |f| self.pat_moves_non_copy_ty(p, f.ty),
                                )
                            });
                        }
                    }
                    TypeKind::Struct(st) => {
                        let nf = st.fields.len();
                        return elems.iter().enumerate().any(|(i, p)| {
                            let fi = match rest_pos {
                                Some(rp) if i >= *rp => nf.saturating_sub(elems.len() - i),
                                _ => i,
                            };
                            st.fields.get(fi).map_or_else(
                                || pat_moves_value(p),
                                |f| self.pat_moves_non_copy_ty(p, f.ty),
                            )
                        });
                    }
                    _ => {}
                }
                elems.iter().any(pat_moves_value)
            }
            PatKind::Tuple { elems, rest_pos } => {
                if let TypeKind::Tuple(tt) = self.sema.types.get(ty).clone() {
                    let nf = tt.elems.len();
                    return elems.iter().enumerate().any(|(i, p)| {
                        let fi = match rest_pos {
                            Some(rp) if i >= *rp => nf.saturating_sub(elems.len() - i),
                            _ => i,
                        };
                        tt.elems.get(fi).map_or_else(
                            || pat_moves_value(p),
                            |&ety| self.pat_moves_non_copy_ty(p, ety),
                        )
                    });
                }
                elems.iter().any(pat_moves_value)
            }
            PatKind::Struct { path, fields, .. } => {
                match self.sema.types.get(ty).clone() {
                    TypeKind::Struct(st) => {
                        return fields.iter().any(|fp| {
                            st.fields.iter().find(|f| f.name == fp.name).map_or_else(
                                || pat_moves_value(&fp.pat),
                                |f| self.pat_moves_non_copy_ty(&fp.pat, f.ty),
                            )
                        });
                    }
                    TypeKind::Enum(et) => {
                        if let Some(vname) = path.last()
                            && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                        {
                            return fields.iter().any(|fp| {
                                v.fields.iter().find(|f| f.name == fp.name).map_or_else(
                                    || pat_moves_value(&fp.pat),
                                    |f| self.pat_moves_non_copy_ty(&fp.pat, f.ty),
                                )
                            });
                        }
                    }
                    _ => {}
                }
                fields.iter().any(|fp| pat_moves_value(&fp.pat))
            }
            PatKind::Or(alts) => alts.iter().any(|a| self.pat_moves_non_copy_ty(a, ty)),
            PatKind::Slice {
                prefix,
                rest,
                suffix,
            } => {
                if let TypeKind::Array { elem, .. } | TypeKind::Slice(elem) =
                    *self.sema.types.get(ty)
                {
                    return prefix.iter().any(|p| self.pat_moves_non_copy_ty(p, elem))
                        || (rest.as_ref().is_some_and(|r| r.is_some())
                            && self.sema.type_is_non_copy_for_capture(elem))
                        || suffix.iter().any(|p| self.pat_moves_non_copy_ty(p, elem));
                }
                pat_moves_value(pat)
            }
            PatKind::Ref { .. }
            | PatKind::Wildcard
            | PatKind::Lit(_)
            | PatKind::Range { .. }
            | PatKind::Path(_)
            | PatKind::QualifiedPath { .. } => false,
        }
    }
}

fn pat_moves_value(pat: &Pat) -> bool {
    match &pat.kind {
        PatKind::Ident { by_ref, subpat, .. } => {
            !*by_ref || subpat.as_deref().is_some_and(pat_moves_value)
        }
        PatKind::TupleStruct { elems, .. } | PatKind::Tuple { elems, .. } => {
            elems.iter().any(pat_moves_value)
        }
        PatKind::Struct { fields, .. } => fields.iter().any(|fp| pat_moves_value(&fp.pat)),
        PatKind::Slice {
            prefix,
            rest,
            suffix,
        } => {
            prefix.iter().any(pat_moves_value)
                || rest.as_ref().is_some_and(|r| r.is_some())
                || suffix.iter().any(pat_moves_value)
        }
        PatKind::Or(alts) => alts.iter().any(pat_moves_value),
        PatKind::Ref { .. }
        | PatKind::Wildcard
        | PatKind::Lit(_)
        | PatKind::Range { .. }
        | PatKind::Path(_)
        | PatKind::QualifiedPath { .. } => false,
    }
}

fn root_place_ident(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() => {
            Some(segs[0].as_str())
        }
        ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => root_place_ident(base),
        ExprKind::Unary {
            op: UnaryOp::Deref,
            expr: inner,
        } => root_place_ident(inner),
        _ => None,
    }
}

fn is_hir_lvalue(expr: &HirExpr) -> bool {
    matches!(
        expr.kind,
        HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::Field { .. }
            | HirExprKind::UnionField { .. }
            | HirExprKind::Index { .. }
            | HirExprKind::Unary {
                op: UnaryOp::Deref,
                ..
            }
    )
}

pub(super) fn collect_pat_bindings(pat: &Pat, out: &mut BTreeSet<String>) {
    match &pat.kind {
        PatKind::Ident { name, subpat, .. } => {
            out.insert(name.clone());
            if let Some(sp) = subpat {
                collect_pat_bindings(sp, out);
            }
        }
        PatKind::TupleStruct { elems, .. } | PatKind::Tuple { elems, .. } => {
            for e in elems {
                collect_pat_bindings(e, out);
            }
        }
        PatKind::Struct { fields, .. } => {
            for fp in fields {
                collect_pat_bindings(&fp.pat, out);
            }
        }
        PatKind::Slice {
            prefix,
            rest,
            suffix,
        } => {
            for p in prefix {
                collect_pat_bindings(p, out);
            }
            if let Some(Some(rname)) = rest {
                out.insert(rname.clone());
            }
            for s in suffix {
                collect_pat_bindings(s, out);
            }
        }
        PatKind::Ref { inner, .. } => collect_pat_bindings(inner, out),
        PatKind::Or(alts) => {
            for a in alts {
                collect_pat_bindings(a, out);
            }
        }
        PatKind::Wildcard
        | PatKind::Lit(_)
        | PatKind::Range { .. }
        | PatKind::Path(_)
        | PatKind::QualifiedPath { .. } => {}
    }
}

pub(super) fn patch_provisional_try_block(block: &mut HirBlock, ret_ty: TypeId, types: &TypeTable) {
    for st in &mut block.stmts {
        match st {
            HirStmt::Let { init: Some(e), .. } | HirStmt::Expr { expr: e, .. } => {
                patch_provisional_try_returns(e, ret_ty, types);
            }
            HirStmt::Let { init: None, .. } | HirStmt::StorageDead { .. } => {}
        }
    }
    if let Some(t) = &mut block.tail {
        patch_provisional_try_returns(t, ret_ty, types);
    }
}

fn patch_provisional_ret_val(v: &mut HirExpr, ret_ty: TypeId, types: &TypeTable) {
    if v.ty == ret_ty {
        return;
    }
    match &mut v.kind {
        HirExprKind::EnumInit {
            variant_idx,
            discriminant,
            fields,
        } => {
            if let TypeKind::Enum(ret_et) = types.get(ret_ty) {
                if fields.is_empty()
                    && let Some((ni, nv)) = ret_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, var)| var.name == "None" && var.fields.is_empty())
                {
                    *variant_idx = ni;
                    *discriminant = nv.discriminant;
                    v.ty = ret_ty;
                } else if fields.len() == 1 {
                    let target_vname = match types.get(v.ty) {
                        TypeKind::Enum(orig_et) => orig_et
                            .variants
                            .get(*variant_idx)
                            .map(|ov| ov.name.as_str())
                            .unwrap_or("Err"),
                        _ => "Err",
                    };
                    if let Some((vi, vv)) = ret_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, var)| var.name == target_vname && var.fields.len() == 1)
                    {
                        *variant_idx = vi;
                        *discriminant = vv.discriminant;
                        v.ty = ret_ty;
                    }
                }
            }
        }
        HirExprKind::Block { block, .. } => {
            if let Some(tail) = &mut block.tail
                && tail.ty == v.ty
            {
                patch_provisional_ret_val(tail, ret_ty, types);
                if tail.ty == ret_ty {
                    block.ty = ret_ty;
                    v.ty = ret_ty;
                }
            }
        }
        _ => {}
    }
}

pub(super) fn patch_provisional_try_returns(expr: &mut HirExpr, ret_ty: TypeId, types: &TypeTable) {
    match &mut expr.kind {
        HirExprKind::Return { value: Some(v) } => {
            patch_provisional_try_returns(v, ret_ty, types);
            patch_provisional_ret_val(v, ret_ty, types);
        }
        HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
            patch_provisional_try_block(block, ret_ty, types);
        }
        HirExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            patch_provisional_try_returns(cond, ret_ty, types);
            patch_provisional_try_block(then_blk, ret_ty, types);
            if let Some(ee) = else_expr {
                patch_provisional_try_returns(ee, ret_ty, types);
            }
        }
        HirExprKind::Match {
            scrutinee, arms, ..
        } => {
            patch_provisional_try_returns(scrutinee, ret_ty, types);
            for a in arms {
                if let Some(g) = &mut a.guard {
                    patch_provisional_try_returns(g, ret_ty, types);
                }
                patch_provisional_try_returns(&mut a.body, ret_ty, types);
            }
        }
        HirExprKind::Break { value: Some(e), .. }
        | HirExprKind::Unary { expr: e, .. }
        | HirExprKind::Cast { expr: e }
        | HirExprKind::UnsizeToDyn { expr: e, .. }
        | HirExprKind::DynUpcast { expr: e, .. }
        | HirExprKind::Transmute(e)
        | HirExprKind::UnionInit { value: e, .. }
        | HirExprKind::ArrayRepeat { value: e, .. }
        | HirExprKind::Field { base: e, .. }
        | HirExprKind::UnionField { base: e, .. }
        | HirExprKind::ArrayToSlice { array_ptr: e, .. }
        | HirExprKind::DropBoxDyn { ptr: e, .. }
        | HirExprKind::SliceLen(e)
        | HirExprKind::SlicePtr(e)
        | HirExprKind::Await { into_fut: e, .. } => {
            patch_provisional_try_returns(e, ret_ty, types);
        }
        HirExprKind::Binary { lhs, rhs, .. }
        | HirExprKind::Assign { lhs, rhs }
        | HirExprKind::CompoundAssign { lhs, rhs, .. }
        | HirExprKind::Index {
            base: lhs,
            index: rhs,
        }
        | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
        | HirExprKind::PtrWrite {
            dst: lhs, val: rhs, ..
        }
        | HirExprKind::AssertEq { lhs, rhs, .. } => {
            patch_provisional_try_returns(lhs, ret_ty, types);
            patch_provisional_try_returns(rhs, ret_ty, types);
        }
        HirExprKind::InlineAsm {
            operands, labels, ..
        } => {
            for op in operands {
                match op {
                    HirAsmOperand::In { expr, .. } => {
                        patch_provisional_try_returns(expr, ret_ty, types);
                    }
                    HirAsmOperand::Out { place: Some(p), .. } => {
                        patch_provisional_try_returns(p, ret_ty, types);
                    }
                    HirAsmOperand::Out { place: None, .. } => {}
                    HirAsmOperand::InOut {
                        in_expr, out_place, ..
                    } => {
                        patch_provisional_try_returns(in_expr, ret_ty, types);
                        if let Some(p) = out_place {
                            patch_provisional_try_returns(p, ret_ty, types);
                        }
                    }
                }
            }
            for blk in labels {
                patch_provisional_try_block(blk, ret_ty, types);
            }
        }
        HirExprKind::AtomicOp { ptr, val, val2, .. } => {
            if let Some(p) = ptr {
                patch_provisional_try_returns(p, ret_ty, types);
            }
            if let Some(v) = val {
                patch_provisional_try_returns(v, ret_ty, types);
            }
            if let Some(v2) = val2 {
                patch_provisional_try_returns(v2, ret_ty, types);
            }
        }
        HirExprKind::BuiltinInt { lhs, rhs, .. } | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
            patch_provisional_try_returns(lhs, ret_ty, types);
            if let Some(r) = rhs {
                patch_provisional_try_returns(r, ret_ty, types);
            }
        }
        HirExprKind::Slice {
            base, start, end, ..
        } => {
            patch_provisional_try_returns(base, ret_ty, types);
            if let Some(s) = start {
                patch_provisional_try_returns(s, ret_ty, types);
            }
            if let Some(e) = end {
                patch_provisional_try_returns(e, ret_ty, types);
            }
        }
        HirExprKind::CallDirect { args, .. }
        | HirExprKind::CallExtern { args, .. }
        | HirExprKind::TupleInit(args)
        | HirExprKind::ArrayInit(args)
        | HirExprKind::FormatPrint { args, .. }
        | HirExprKind::Panic { args, .. } => {
            for a in args {
                patch_provisional_try_returns(a, ret_ty, types);
            }
        }
        HirExprKind::CallIndirect { callee, args } => {
            patch_provisional_try_returns(callee, ret_ty, types);
            for a in args {
                patch_provisional_try_returns(a, ret_ty, types);
            }
        }
        HirExprKind::DynMethodCall { receiver, args, .. } => {
            patch_provisional_try_returns(receiver, ret_ty, types);
            for a in args {
                patch_provisional_try_returns(a, ret_ty, types);
            }
        }
        HirExprKind::StructInit { fields } | HirExprKind::EnumInit { fields, .. } => {
            for (_, f) in fields {
                patch_provisional_try_returns(f, ret_ty, types);
            }
        }
        _ => {}
    }
}

pub(super) fn collect_field_capture_uses(
    expr: &Expr,
    bound: &mut Vec<BTreeSet<String>>,
    whole: &mut BTreeSet<String>,
    fields: &mut BTreeMap<String, Vec<String>>,
) {
    let is_bound = |name: &str, b: &[BTreeSet<String>]| b.iter().any(|s| s.contains(name));
    match &expr.kind {
        ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } => {
            if segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && !is_bound(&segs[0], bound)
            {
                whole.insert(segs[0].clone());
            }
        }
        ExprKind::Field { base, field } => {
            if let Some(fname) = field_name_key(field)
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &base.kind
                && segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && !is_bound(&segs[0], bound)
            {
                let entry = fields.entry(segs[0].clone()).or_default();
                if !entry.contains(&fname) {
                    entry.push(fname);
                }
                return;
            }
            collect_field_capture_uses(base, bound, whole, fields);
        }
        ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
            collect_block_field_capture_uses(block, bound, whole, fields);
        }
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            bound.push(BTreeSet::new());
            collect_field_capture_uses(cond, bound, whole, fields);
            collect_block_field_capture_uses(then_blk, bound, whole, fields);
            bound.pop();
            if let Some(ee) = else_expr {
                collect_field_capture_uses(ee, bound, whole, fields);
            }
        }
        ExprKind::IfLet {
            pat,
            scrutinee,
            then_blk,
            else_expr,
        } => {
            collect_field_capture_uses(scrutinee, bound, whole, fields);
            bound.push(BTreeSet::new());
            collect_pat_bindings(pat, bound.last_mut().unwrap());
            collect_block_field_capture_uses(then_blk, bound, whole, fields);
            bound.pop();
            if let Some(ee) = else_expr {
                collect_field_capture_uses(ee, bound, whole, fields);
            }
        }
        ExprKind::Let { pat, scrutinee } => {
            collect_field_capture_uses(scrutinee, bound, whole, fields);
            if let Some(top) = bound.last_mut() {
                collect_pat_bindings(pat, top);
            }
        }
        ExprKind::While { cond, body, .. } => {
            bound.push(BTreeSet::new());
            collect_field_capture_uses(cond, bound, whole, fields);
            collect_block_field_capture_uses(body, bound, whole, fields);
            bound.pop();
        }
        ExprKind::WhileLet {
            pat,
            scrutinee,
            body,
            ..
        } => {
            collect_field_capture_uses(scrutinee, bound, whole, fields);
            bound.push(BTreeSet::new());
            collect_pat_bindings(pat, bound.last_mut().unwrap());
            collect_block_field_capture_uses(body, bound, whole, fields);
            bound.pop();
        }
        ExprKind::For {
            pat, iter, body, ..
        } => {
            collect_field_capture_uses(iter, bound, whole, fields);
            bound.push(BTreeSet::new());
            collect_pat_bindings(pat, bound.last_mut().unwrap());
            collect_block_field_capture_uses(body, bound, whole, fields);
            bound.pop();
        }
        ExprKind::Match { scrutinee, arms } => {
            collect_field_capture_uses(scrutinee, bound, whole, fields);
            for arm in arms {
                bound.push(BTreeSet::new());
                collect_pat_bindings(&arm.pat, bound.last_mut().unwrap());
                if let Some(g) = &arm.guard {
                    collect_field_capture_uses(g, bound, whole, fields);
                }
                collect_field_capture_uses(&arm.body, bound, whole, fields);
                bound.pop();
            }
        }
        ExprKind::Break { value: Some(v), .. } | ExprKind::Return { value: Some(v) } => {
            collect_field_capture_uses(v, bound, whole, fields);
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Cast { expr: inner, .. }
        | ExprKind::Try(inner) => {
            collect_field_capture_uses(inner, bound, whole, fields);
        }
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs }
        | ExprKind::CompoundAssign { lhs, rhs, .. } => {
            collect_field_capture_uses(lhs, bound, whole, fields);
            collect_field_capture_uses(rhs, bound, whole, fields);
        }
        ExprKind::Call { callee, args } => {
            collect_field_capture_uses(callee, bound, whole, fields);
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::MethodCall { receiver, args, .. } => {
            collect_field_capture_uses(receiver, bound, whole, fields);
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::Index { base, index } => {
            collect_field_capture_uses(base, bound, whole, fields);
            collect_field_capture_uses(index, bound, whole, fields);
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => {
            for e in es {
                collect_field_capture_uses(e, bound, whole, fields);
            }
        }
        ExprKind::ArrayRepeat { value, count } => {
            collect_field_capture_uses(value, bound, whole, fields);
            collect_field_capture_uses(count, bound, whole, fields);
        }
        ExprKind::StructLit {
            fields: sfields,
            base,
            ..
        } => {
            for (_, fe) in sfields {
                collect_field_capture_uses(fe, bound, whole, fields);
            }
            if let Some(b) = base {
                collect_field_capture_uses(b, bound, whole, fields);
            }
        }
        ExprKind::Range { start, end, .. } => {
            if let Some(s) = start {
                collect_field_capture_uses(s, bound, whole, fields);
            }
            if let Some(e) = end {
                collect_field_capture_uses(e, bound, whole, fields);
            }
        }
        ExprKind::Closure {
            params, body: sub, ..
        } => {
            bound.push(BTreeSet::new());
            for cp in params {
                collect_pat_bindings(&cp.pat, bound.last_mut().unwrap());
            }
            collect_field_capture_uses(sub, bound, whole, fields);
            bound.pop();
        }
        ExprKind::Async { body, .. } => {
            collect_block_field_capture_uses(body, bound, whole, fields);
        }
        ExprKind::FormatPrint { args, .. } | ExprKind::Panic { args, .. } => {
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::FormatWrite { target, args, .. } => {
            collect_field_capture_uses(target, bound, whole, fields);
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::AssertEq { lhs, rhs, .. } => {
            collect_field_capture_uses(lhs, bound, whole, fields);
            collect_field_capture_uses(rhs, bound, whole, fields);
        }
        _ => {}
    }
}

fn collect_block_field_capture_uses(
    block: &Block,
    bound: &mut Vec<BTreeSet<String>>,
    whole: &mut BTreeSet<String>,
    fields: &mut BTreeMap<String, Vec<String>>,
) {
    bound.push(BTreeSet::new());
    for st in &block.stmts {
        match &st.kind {
            StmtKind::Let {
                pat,
                init,
                else_blk,
                ..
            } => {
                if let Some(ie) = init {
                    collect_field_capture_uses(ie, bound, whole, fields);
                }
                if let Some(eb) = else_blk {
                    collect_block_field_capture_uses(eb, bound, whole, fields);
                }
                collect_pat_bindings(pat, bound.last_mut().unwrap());
            }
            StmtKind::Expr { expr, .. } => {
                collect_field_capture_uses(expr, bound, whole, fields);
            }
            StmtKind::Item(_) => {}
        }
    }
    if let Some(t) = &block.tail {
        collect_field_capture_uses(t, bound, whole, fields);
    }
    bound.pop();
}
