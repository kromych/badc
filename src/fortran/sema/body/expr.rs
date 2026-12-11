//! Expression lowering, indexing/substrings, host capture, and statement-function substitution.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::super::const_eval::{
    ac_bases_compatible, eval_const_expr, promote_ac_base, substring_char_len, triplet_count,
    triplet_static_dim,
};
use super::super::intrinsics::{is_compile_time_inquiry, lookup_intrinsic_fn};
use super::super::{
    MAX_STATIC_OBJECT_BYTES, const_base_assignable, default_const_for_type,
    default_init_bytes_for_type, try_coerce_scalar_const, zero_const_for_type,
};
use super::call::{base_types_compatible, char_const_lens_match, elemental_ret_type};
use super::sig::implicit_type_of;
use super::{ConstructVarShadow, ProcAnalyzer, STMT_FN_PARAM_BASE, StmtFuncDef};

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub(super) fn resolve_type_spec_or(
        &mut self,
        ts: &TypeSpec,
        span: Span,
        fallback: BaseType,
    ) -> BaseType {
        let res = {
            let env = self.const_env();
            self.ctx.resolve_type_spec(ts, &env, span)
        };
        match res {
            Ok(bt) => bt,
            Err(e) => {
                self.ctx.errors.push(e);
                fallback
            }
        }
    }

    pub(super) fn is_func_result_name(&self, name: &str) -> bool {
        self.proc_kind == SubprogramKind::Function
            && self.result_name.as_deref().unwrap_or(&self.proc_name) == name
    }

    pub(super) fn reject_null_expr(&mut self, e: &HirExpr, what: &str) -> bool {
        if is_null_intrinsic(e) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("NULL() is not valid in {what}"),
            ));
            true
        } else {
            false
        }
    }

    pub(super) fn hir_expr_value_is_modifiable(&self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Local(lid) => {
                !self.active_do_lids.contains(lid)
                    && (self.locals[lid.0 as usize].is_pointer
                        || !self.intent_in_lids.contains(lid))
            }
            HirExprKind::Global(_)
            | HirExprKind::Call {
                ret_is_pointer: true,
                ..
            } => true,
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                (hir_expr_is_lvalue_designator(base)
                    && self
                        .ctx
                        .types
                        .get_derived(*derived_id)
                        .fields
                        .get(*field_idx)
                        .is_some_and(|f| f.is_pointer))
                    || self.hir_expr_value_is_modifiable(base)
            }
            HirExprKind::ArrayIndex { base, .. }
            | HirExprKind::ArraySection { base, .. }
            | HirExprKind::Substring { base, .. } => self.hir_expr_value_is_modifiable(base),
            _ => false,
        }
    }

    pub(super) fn hir_expr_slot_is_modifiable(&self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Local(lid) => {
                !self.active_do_lids.contains(lid) && !self.intent_in_lids.contains(lid)
            }
            HirExprKind::Global(_) => true,
            HirExprKind::Field { base, .. } => self.hir_expr_value_is_modifiable(base),
            _ => false,
        }
    }

    pub(super) fn hir_expr_alloc_ptr(&self, e: &HirExpr) -> (bool, bool) {
        match &e.kind {
            HirExprKind::Local(lid) => {
                let l = &self.locals[lid.0 as usize];
                (l.is_allocatable, l.is_pointer)
            }
            HirExprKind::Global(gid) => {
                let g = &self.ctx.globals[gid.0 as usize];
                (g.is_allocatable, g.is_pointer)
            }
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                if base.ty.is_array() || !hir_expr_is_lvalue_designator(base) {
                    (false, false)
                } else {
                    self.ctx
                        .types
                        .get_derived(*derived_id)
                        .fields
                        .get(*field_idx)
                        .map_or((false, false), |f| (f.is_allocatable, f.is_pointer))
                }
            }
            _ => (false, false),
        }
    }

    pub(super) fn hir_expr_is_pointer(&self, e: &HirExpr) -> bool {
        self.hir_expr_alloc_ptr(e).1
            || matches!(
                e.kind,
                HirExprKind::Call {
                    ret_is_pointer: true,
                    ..
                }
            )
    }

    pub(super) fn stmt_func_candidate<'s>(
        &self,
        stmt: &'s Stmt,
        param_names: &BTreeSet<String>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        attr_target: &BTreeSet<String>,
        extra_blocked: impl Fn(&str) -> bool,
    ) -> Option<(&'s String, &'s [CallArg], &'s Expr)> {
        if let StmtKind::Assign { lhs, rhs } = &stmt.kind
            && let ExprKind::CallOrIndex { base, args } = &lhs.kind
            && let ExprKind::Var(fname) = &base.kind
            && fname != &self.proc_name
            && !self.is_func_result_name(fname)
            && !self.is_array_name(fname)
            && !self.constants.contains_key(fname)
            && !self.derived_map.contains_key(fname)
            && !self.intrinsic_names.contains_key(fname)
            && !self.mod_vars.contains_key(fname)
            && !self.visible_procs.contains_key(fname)
            && !self.generics.contains_key(fname)
            && !self.external_names.contains_key(fname)
            && !param_names.contains(fname)
            && !self.init_exprs_map.contains_key(fname)
            && !self.saved_vars.contains(fname)
            && !attr_alloc.contains(fname)
            && !attr_ptr.contains(fname)
            && !attr_target.contains(fname)
            && !extra_blocked(fname)
            && args.iter().all(|a| {
                matches!(
                    a,
                    CallArg::Value {
                        keyword: None,
                        expr: Expr {
                            kind: ExprKind::Var(_),
                            ..
                        }
                    }
                )
            })
        {
            Some((fname, args, rhs))
        } else {
            None
        }
    }

    /// Capture a host local variable (and recursively any host locals referenced in its
    /// runtime dimension bounds or dynamic character length expression) into this internal proc.
    pub(super) fn capture_host_local(&mut self, hlid: LocalId, bind_in_scope: bool) -> LocalId {
        let hname = self.host.as_deref().expect("host").host_locals[hlid.0 as usize]
            .name
            .clone();
        if let Some(&existing) = self.captured_host_locals.get(&hlid) {
            if bind_in_scope {
                let ty = self.locals[existing.0 as usize].ty.clone();
                self.local_map.insert(hname.clone(), existing);
                if ty.base != BaseType::Procedure {
                    self.var_types.insert(hname, ty);
                }
            }
            return existing;
        }
        let (ty, is_alloc, is_ptr, is_host_opt, is_host_intent_in, host_dims, host_clen, cap_idx) = {
            let h = self.host.as_deref_mut().expect("host");
            let loc = &h.host_locals[hlid.0 as usize];
            let ty = loc.ty.clone();
            let is_alloc = loc.is_allocatable;
            let is_ptr = loc.is_pointer;
            let is_host_opt = h.host_optional_lids.contains(&hlid);
            let is_host_intent_in = h.host_intent_in_lids.contains(&hlid);
            let host_dims = loc.dim_exprs.clone();
            let host_clen = loc.char_len_expr.clone();
            let cap_idx = if let Some(&ci) = h.shared_capture_map.get(&hlid) {
                ci
            } else {
                let ci = h.shared_captures.len();
                h.shared_captures.push(hlid);
                h.shared_capture_map.insert(hlid, ci);
                ci
            };
            (
                ty,
                is_alloc,
                is_ptr,
                is_host_opt,
                is_host_intent_in,
                host_dims,
                host_clen,
                cap_idx,
            )
        };
        let lid = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id: lid,
            name: if bind_in_scope {
                hname.clone()
            } else {
                format!("__host_{}_{hname}", hlid.0)
            },
            ty: ty.clone(),
            storage: LocalStorage::HostVar {
                host_capture_idx: cap_idx,
            },
            is_allocatable: is_alloc,
            is_pointer: is_ptr,
            is_block_scoped: false,
            dim_exprs: Vec::new(),
            char_len_expr: None,
            init_expr: None,
        });
        if is_host_opt {
            self.optional_param_lids.insert(lid);
        }
        if is_host_intent_in {
            self.intent_in_lids.insert(lid);
        }
        self.captured_host_locals.insert(hlid, lid);
        if bind_in_scope {
            self.local_map.insert(hname.clone(), lid);
            if ty.base != BaseType::Procedure {
                self.var_types.insert(hname, ty);
            }
        }
        if !host_dims.is_empty() {
            let remapped: Vec<HirDimExpr> = host_dims
                .iter()
                .map(|d| HirDimExpr {
                    lower: self.remap_host_expr(&d.lower),
                    upper: d.upper.as_ref().map(|u| self.remap_host_expr(u)),
                })
                .collect();
            self.locals[lid.0 as usize].dim_exprs = remapped;
        }
        if let Some(ref cl) = host_clen {
            let remapped = self.remap_host_expr(cl);
            self.locals[lid.0 as usize].char_len_expr = Some(remapped);
        }
        lid
    }

    pub(super) fn is_visible_stmt_func(&self, name: &str) -> bool {
        self.stmt_funcs.contains_key(name)
            || (!self.shadowed_host_names.contains(name)
                && !self.local_map.contains_key(name)
                && !self.constants.contains_key(name)
                && !self.mod_vars.contains_key(name)
                && !self.visible_procs.contains_key(name)
                && !self.generics.contains_key(name)
                && !self.derived_map.contains_key(name)
                && !self.external_names.contains_key(name)
                && !self.intrinsic_names.contains_key(name)
                && self
                    .host
                    .as_deref()
                    .is_some_and(|h| h.host_stmt_funcs.contains_key(name)))
    }

    pub(super) fn remap_host_sf_callee(
        &mut self,
        callee: &HirCallee,
        local_remap: &BTreeMap<LocalId, LocalId>,
    ) -> HirCallee {
        match callee {
            HirCallee::DummyProc(hlid) => {
                HirCallee::DummyProc(self.capture_host_local(*hlid, false))
            }
            HirCallee::ProcPtr(e) => {
                HirCallee::ProcPtr(Box::new(self.remap_host_sf_expr(e, local_remap)))
            }
            other => other.clone(),
        }
    }

    pub(super) fn remap_host_sf_ac_item(
        &mut self,
        item: &HirArrayCtorItem,
        local_remap: &BTreeMap<LocalId, LocalId>,
    ) -> HirArrayCtorItem {
        match item {
            HirArrayCtorItem::Expr(e) => {
                HirArrayCtorItem::Expr(self.remap_host_sf_expr(e, local_remap))
            }
            HirArrayCtorItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                let ns = self.remap_host_sf_expr(start, local_remap);
                let ne = self.remap_host_sf_expr(end, local_remap);
                let nst = step
                    .as_ref()
                    .map(|s| self.remap_host_sf_expr(s, local_remap));
                let old_ty = self.host.as_deref().expect("host").host_locals[var.0 as usize]
                    .ty
                    .clone();
                let uid = self.ctx.next_anon_id;
                self.ctx.next_anon_id += 1;
                let new_var = LocalId(self.locals.len() as u32);
                self.locals.push(HirLocal {
                    id: new_var,
                    name: format!("__hsf_do_{uid}"),
                    ty: old_ty,
                    storage: LocalStorage::Stack,
                    is_allocatable: false,
                    is_pointer: false,
                    is_block_scoped: true,
                    dim_exprs: Vec::new(),
                    char_len_expr: None,
                    init_expr: None,
                });
                let mut inner_remap = local_remap.clone();
                inner_remap.insert(*var, new_var);
                HirArrayCtorItem::ImpliedDo {
                    items: items
                        .iter()
                        .map(|it| self.remap_host_sf_ac_item(it, &inner_remap))
                        .collect(),
                    var: new_var,
                    start: ns,
                    end: ne,
                    step: nst,
                }
            }
        }
    }

    pub(super) fn remap_host_sf_expr(
        &mut self,
        expr: &HirExpr,
        local_remap: &BTreeMap<LocalId, LocalId>,
    ) -> HirExpr {
        let kind = match &expr.kind {
            HirExprKind::Local(hlid) => {
                if hlid.0 >= STMT_FN_PARAM_BASE {
                    HirExprKind::Local(*hlid)
                } else if let Some(&nlid) = local_remap.get(hlid) {
                    HirExprKind::Local(nlid)
                } else {
                    HirExprKind::Local(self.capture_host_local(*hlid, false))
                }
            }
            HirExprKind::Cast {
                expr: inner,
                target_base,
            } => HirExprKind::Cast {
                expr: Box::new(self.remap_host_sf_expr(inner, local_remap)),
                target_base: *target_base,
            },
            HirExprKind::Unary { op, expr: inner } => HirExprKind::Unary {
                op: op.clone(),
                expr: Box::new(self.remap_host_sf_expr(inner, local_remap)),
            },
            HirExprKind::Binary { op, lhs, rhs } => HirExprKind::Binary {
                op: op.clone(),
                lhs: Box::new(self.remap_host_sf_expr(lhs, local_remap)),
                rhs: Box::new(self.remap_host_sf_expr(rhs, local_remap)),
            },
            HirExprKind::ComplexCtor { re, im } => HirExprKind::ComplexCtor {
                re: Box::new(self.remap_host_sf_expr(re, local_remap)),
                im: Box::new(self.remap_host_sf_expr(im, local_remap)),
            },
            HirExprKind::IntrinsicCall { kind, args } => HirExprKind::IntrinsicCall {
                kind: *kind,
                args: args
                    .iter()
                    .map(|a| a.as_ref().map(|e| self.remap_host_sf_expr(e, local_remap)))
                    .collect(),
            },
            HirExprKind::Call {
                callee,
                args,
                is_elemental,
                ret_is_pointer,
                ret_is_allocatable,
            } => HirExprKind::Call {
                callee: self.remap_host_sf_callee(callee, local_remap),
                args: args
                    .iter()
                    .map(|a| match a {
                        HirCallArg::Expr {
                            expr: ae,
                            pass_by_value,
                            is_value,
                            may_write,
                            force_copy,
                            pass_as_descriptor,
                            is_proc_arg,
                            pass_char_len,
                            formal_is_opt_non_ap,
                            formal_is_pointer,
                            formal_is_assumed_rank,
                            formal_rank,
                        } => HirCallArg::Expr {
                            expr: self.remap_host_sf_expr(ae, local_remap),
                            pass_by_value: *pass_by_value,
                            is_value: *is_value,
                            may_write: *may_write,
                            force_copy: *force_copy,
                            pass_as_descriptor: *pass_as_descriptor,
                            is_proc_arg: *is_proc_arg,
                            pass_char_len: *pass_char_len,
                            formal_is_opt_non_ap: *formal_is_opt_non_ap,
                            formal_is_pointer: *formal_is_pointer,
                            formal_is_assumed_rank: *formal_is_assumed_rank,
                            formal_rank: *formal_rank,
                        },
                        other => other.clone(),
                    })
                    .collect(),
                is_elemental: *is_elemental,
                ret_is_pointer: *ret_is_pointer,
                ret_is_allocatable: *ret_is_allocatable,
            },
            HirExprKind::ProcRef(callee) => {
                HirExprKind::ProcRef(self.remap_host_sf_callee(callee, local_remap))
            }
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => HirExprKind::Field {
                base: Box::new(self.remap_host_sf_expr(base, local_remap)),
                derived_id: *derived_id,
                field_idx: *field_idx,
            },
            HirExprKind::Substring { base, start, end } => HirExprKind::Substring {
                base: Box::new(self.remap_host_sf_expr(base, local_remap)),
                start: start
                    .as_ref()
                    .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
                end: end
                    .as_ref()
                    .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
            },
            HirExprKind::ArrayIndex { base, indices } => HirExprKind::ArrayIndex {
                base: Box::new(self.remap_host_sf_expr(base, local_remap)),
                indices: indices
                    .iter()
                    .map(|i| self.remap_host_sf_expr(i, local_remap))
                    .collect(),
            },
            HirExprKind::ArraySection { base, subscripts } => HirExprKind::ArraySection {
                base: Box::new(self.remap_host_sf_expr(base, local_remap)),
                subscripts: subscripts
                    .iter()
                    .map(|s| match s {
                        HirSubscript::Scalar(e) => {
                            HirSubscript::Scalar(self.remap_host_sf_expr(e, local_remap))
                        }
                        HirSubscript::Triplet { start, end, stride } => HirSubscript::Triplet {
                            start: start
                                .as_ref()
                                .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
                            end: end
                                .as_ref()
                                .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
                            stride: stride
                                .as_ref()
                                .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
                        },
                        HirSubscript::Vector(e) => {
                            HirSubscript::Vector(self.remap_host_sf_expr(e, local_remap))
                        }
                    })
                    .collect(),
            },
            HirExprKind::StructCtor { derived_id, fields } => HirExprKind::StructCtor {
                derived_id: *derived_id,
                fields: fields
                    .iter()
                    .map(|f| self.remap_host_sf_expr(f, local_remap))
                    .collect(),
            },
            HirExprKind::ArrayCtor { items, char_len } => HirExprKind::ArrayCtor {
                items: items
                    .iter()
                    .map(|it| self.remap_host_sf_ac_item(it, local_remap))
                    .collect(),
                char_len: char_len
                    .as_ref()
                    .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
            },
            other => other.clone(),
        };
        HirExpr::new(expr.ty.clone(), kind, expr.span)
    }

    pub(super) fn remap_host_expr(&mut self, expr: &HirExpr) -> HirExpr {
        self.remap_host_sf_expr(expr, &BTreeMap::new())
    }

    /// Resolve a variable name in local -> module (own USE) -> host -> implicit order.
    pub(super) fn resolve_or_implicit_var(&mut self, name: &str, span: Span) -> LocalId {
        if let Some(&lid) = self.local_map.get(name) {
            return lid;
        }
        if self.constants.contains_key(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("cannot assign to or modify PARAMETER `{name}`"),
            ));
            let ty = self
                .var_types
                .get(name)
                .cloned()
                .or_else(|| self.constants.get(name).map(ConstVal::ftype))
                .unwrap_or_else(|| FType::scalar(BaseType::INT4));
            let id = LocalId(self.locals.len() as u32);
            self.locals.push(HirLocal {
                id,
                name: String::from(name),
                ty,
                storage: LocalStorage::Stack,
                is_allocatable: false,
                is_pointer: false,
                is_block_scoped: false,
                dim_exprs: Vec::new(),
                char_len_expr: None,
                init_expr: None,
            });
            return id;
        }
        // Module variable proxy (inherited host mod_vars are pre-filtered against host locals).
        if let Some(mv) = self.mod_vars.get(name).cloned()
            && let Some(gid) = mv.global_id
        {
            let lid = self.alloc_local(
                String::from(name),
                mv.ty.clone(),
                LocalStorage::Global(gid),
                mv.is_allocatable,
                mv.is_pointer,
            );
            self.var_types.insert(String::from(name), mv.ty);
            return lid;
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(hlid) = self
                .host
                .as_deref()
                .and_then(|h| h.host_local_map.get(name).copied())
        {
            return self.capture_host_local(hlid, true);
        }
        if self.external_names.contains_key(name)
            || self.intrinsic_names.contains_key(name)
            || self.visible_procs.contains_key(name)
            || self.derived_map.contains_key(name)
            || self.generics.contains_key(name)
            || self.is_visible_stmt_func(name)
            || self.is_non_result_proc_name(name)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("`{name}` is not a variable"),
            ));
            let id = LocalId(self.locals.len() as u32);
            self.locals.push(HirLocal {
                id,
                name: String::from(name),
                ty: FType::scalar(BaseType::INT4),
                storage: LocalStorage::Stack,
                is_allocatable: false,
                is_pointer: false,
                is_block_scoped: false,
                dim_exprs: Vec::new(),
                char_len_expr: None,
                init_expr: None,
            });
            return id;
        }
        // Implicit declaration when IMPLICIT NONE is not active.
        if let Some(bt) = implicit_type_of(&self.implicit, name) {
            let ty = FType::scalar(bt);
            let is_static = self.save_all || self.saved_vars.contains(name);
            let storage = if is_static {
                let gid = self.create_static_local_global(name, &ty, false, false);
                self.ctx.globals[gid.0 as usize].init_bytes =
                    default_init_bytes_for_type(&ty, &self.ctx.types);
                LocalStorage::Global(gid)
            } else {
                LocalStorage::Stack
            };
            let lid = self.alloc_local(String::from(name), ty.clone(), storage, false, false);
            if !is_static && let Some(def_cv) = default_const_for_type(&ty, &self.ctx.types) {
                self.locals[lid.0 as usize].init_expr = Some(HirExpr::new(
                    ty.clone(),
                    HirExprKind::Const(def_cv),
                    Span::DUMMY,
                ));
            }
            self.var_types.insert(String::from(name), ty);
            return lid;
        }
        self.ctx.errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("undeclared variable `{name}` (IMPLICIT NONE is active)"),
        ));
        let ty = FType::scalar(BaseType::INT4);
        self.alloc_local(String::from(name), ty, LocalStorage::Stack, false, false)
    }

    pub(super) fn lower_expr(&mut self, expr: &Expr) -> HirExpr {
        let span = expr.span;
        match &expr.kind {
            ExprKind::IntLit { .. }
            | ExprKind::RealLit { .. }
            | ExprKind::BozLit { .. }
            | ExprKind::StringLit { .. }
            | ExprKind::LogicalLit { .. } => {
                let env = self.const_env();
                let cv = match eval_const_expr(expr, &env) {
                    Some(v) => v,
                    None => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("invalid literal value or KIND specifier"),
                        ));
                        ConstVal::Int(0, self.ctx.opts.default_int_kind)
                    }
                };
                HirExpr::new(cv.ftype(), HirExprKind::Const(cv), span)
            }
            ExprKind::ComplexLit { re, im } => {
                let mut hr = self.lower_expr(re);
                let mut hi = self.lower_expr(im);
                let r_null = self.reject_null_expr(&hr, "COMPLEX literal");
                let i_null = self.reject_null_expr(&hi, "COMPLEX literal");
                let r_ok = !r_null
                    && hr.ty.is_scalar()
                    && (hr.ty.base.is_integer() || hr.ty.base.is_real());
                let i_ok = !i_null
                    && hi.ty.is_scalar()
                    && (hi.ty.base.is_integer() || hi.ty.base.is_real());
                if !r_null && !r_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        hr.span,
                        String::from("COMPLEX literal components must be scalar INTEGER or REAL"),
                    ));
                }
                if !i_null && !i_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        hi.span,
                        String::from("COMPLEX literal components must be scalar INTEGER or REAL"),
                    ));
                }
                let rk = match (r_ok.then_some(hr.ty.base), i_ok.then_some(hi.ty.base)) {
                    (Some(BaseType::Real(a)), Some(BaseType::Real(b))) => a.max(b),
                    (Some(BaseType::Real(a)), _) | (_, Some(BaseType::Real(a))) => a,
                    _ => self.ctx.opts.default_real_kind,
                };
                if !r_ok {
                    hr = HirExpr::new(
                        FType::scalar(BaseType::Real(rk)),
                        HirExprKind::Const(ConstVal::Real(0.0, rk)),
                        hr.span,
                    );
                }
                if !i_ok {
                    hi = HirExpr::new(
                        FType::scalar(BaseType::Real(rk)),
                        HirExprKind::Const(ConstVal::Real(0.0, rk)),
                        hi.span,
                    );
                }
                let hr = Self::coerce_expr_base(hr, BaseType::Real(rk));
                let hi = Self::coerce_expr_base(hi, BaseType::Real(rk));
                HirExpr::new(
                    FType::scalar(BaseType::Complex(rk)),
                    HirExprKind::ComplexCtor {
                        re: Box::new(hr),
                        im: Box::new(hi),
                    },
                    span,
                )
            }
            ExprKind::Paren(inner) => {
                let hi = self.lower_expr(inner);
                if self.reject_assumed_size(&hi, "parenthesized expression") {
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                if hi.ty.base == BaseType::Procedure {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("procedure or procedure pointer cannot be parenthesized"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                hi
            }
            ExprKind::Var(name) => {
                if let Some(&lid) = self.local_map.get(name) {
                    let ty = self.locals[lid.0 as usize].ty.clone();
                    return HirExpr::new(ty, HirExprKind::Local(lid), span);
                }
                if let Some(cv) = self.constants.get(name).cloned() {
                    let ty = cv.ftype();
                    return HirExpr::new(ty, HirExprKind::Const(cv), span);
                }
                if let Some(he) = self.try_lookup_existing_var(name, span) {
                    return he;
                }
                let lid = self.resolve_or_implicit_var(name, span);
                let ty = self.locals[lid.0 as usize].ty.clone();
                HirExpr::new(ty, HirExprKind::Local(lid), span)
            }
            ExprKind::Member { base, field } => {
                let hb = self.lower_expr(base);
                if self.reject_null_expr(&hb, "component reference")
                    || self.reject_assumed_size(&hb, "component reference")
                {
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                if let BaseType::Derived(did) = hb.ty.base {
                    let dt = self.ctx.types.get_derived(did);
                    if let Some((fidx, f)) = dt.find_field(field) {
                        // Component of an array of structs preserves the outer array shape!
                        let res_ty = if let Some(outer_arr) = &hb.ty.array {
                            if f.is_pointer || f.is_allocatable || f.ty.is_array() {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    format!(
                                        "cannot access array, POINTER, or ALLOCATABLE component `{field}` of an array"
                                    ),
                                ));
                                return HirExpr::new(
                                    FType::scalar(BaseType::INT4),
                                    HirExprKind::Const(ConstVal::Int(0, 4)),
                                    span,
                                );
                            }
                            FType {
                                base: f.ty.base,
                                array: Some(ArrayType {
                                    kind: ArrayKind::AssumedShape,
                                    dims: outer_arr.dims.clone(),
                                }),
                            }
                        } else {
                            f.ty.clone()
                        };
                        return HirExpr::new(
                            res_ty,
                            HirExprKind::Field {
                                base: Box::new(hb),
                                derived_id: did,
                                field_idx: fidx,
                            },
                            span,
                        );
                    }
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("derived type `{}` has no component `{field}`", dt.name),
                    ));
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("cannot access component `{field}` of non-derived type"),
                    ));
                }
                HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                )
            }
            ExprKind::Substring { base, start, end } => {
                let hb = self.lower_expr(base);
                if self.reject_null_expr(&hb, "substring reference") {
                    return HirExpr::new(
                        FType::scalar(BaseType::Character(CharLen::Const(0))),
                        HirExprKind::Const(ConstVal::Char(Vec::new())),
                        span,
                    );
                }
                if matches!(hb.kind, HirExprKind::Substring { .. }) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("cannot subscript or slice a CHARACTER substring"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::Character(CharLen::Const(0))),
                        HirExprKind::Const(ConstVal::Char(Vec::new())),
                        span,
                    );
                }
                if !hb.ty.base.is_character() {
                    if hb.ty.is_array() {
                        let arg = CallArg::Triplet {
                            start: start.clone(),
                            end: end.clone(),
                            stride: None,
                        };
                        return self.lower_indexing_or_substring(hb, &[arg], span);
                    }
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("substring operation requires CHARACTER operand"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::Character(CharLen::Const(0))),
                        HirExprKind::Const(ConstVal::Char(Vec::new())),
                        span,
                    );
                }
                let hs = start
                    .as_ref()
                    .map(|e| Box::new(self.lower_scalar_int_index(e, "substring bound")));
                let he = end
                    .as_ref()
                    .map(|e| Box::new(self.lower_scalar_int_index(e, "substring bound")));
                let cl = infer_substring_len(&hb.ty.base, hs.as_deref(), he.as_deref());
                HirExpr::new(
                    FType {
                        base: BaseType::Character(cl),
                        array: hb.ty.array.clone(),
                    },
                    HirExprKind::Substring {
                        base: Box::new(hb),
                        start: hs,
                        end: he,
                    },
                    span,
                )
            }
            ExprKind::Unary { op, expr: inner } => {
                let hi = self.lower_expr(inner);
                if self.reject_null_expr(&hi, "unary expression") {
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                self.reject_assumed_size(&hi, "unary expression");
                let op_str = match op {
                    UnaryOp::Plus => "+",
                    UnaryOp::Minus => "-",
                    UnaryOp::Not => ".not.",
                    UnaryOp::Defined(s) => s.as_str(),
                };
                let is_intrinsic_unary = match op {
                    UnaryOp::Plus | UnaryOp::Minus => hi.ty.base.is_numeric(),
                    UnaryOp::Not => hi.ty.base.is_logical(),
                    UnaryOp::Defined(_) => false,
                };
                if !is_intrinsic_unary {
                    let lookup = if matches!(op, UnaryOp::Defined(_)) {
                        format!(".{op_str}.")
                    } else {
                        String::from(op_str)
                    };
                    if let Some(sig) = self.resolve_defined_operator(&lookup, &[&hi.ty]) {
                        let callee = self.callee_from_sig(&sig);
                        let inner_paren = expr_has_paren_in_designator(inner);
                        let args =
                            self.marshal_explicit_args(&sig, &[(None, hi, inner_paren)], span);
                        let ret_ty = elemental_ret_type(&sig, &args);
                        return HirExpr::new(
                            ret_ty,
                            HirExprKind::Call {
                                callee,
                                args,
                                is_elemental: sig.is_elemental,
                                ret_is_pointer: sig.ret_is_pointer,
                                ret_is_allocatable: sig.ret_is_allocatable,
                            },
                            span,
                        );
                    }
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("no matching operator `{lookup}` for operand type"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                let ty = hi.ty.clone();
                HirExpr::new(
                    ty,
                    HirExprKind::Unary {
                        op: op.clone(),
                        expr: Box::new(hi),
                    },
                    span,
                )
            }
            ExprKind::Binary { op, lhs, rhs } => self.lower_binary(op, lhs, rhs, span),
            ExprKind::ArrayCtor { type_spec, items } => {
                let mut ac_char_len: Option<Box<HirExpr>> = None;
                let explicit_base = type_spec.as_ref().and_then(|ts| {
                    if matches!(
                        ts,
                        TypeSpec::Character {
                            len: Some(CharLenSpec::Assumed | CharLenSpec::Deferred),
                            ..
                        }
                    ) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from(
                                "array constructor type-spec cannot have assumed (*) or deferred (:) CHARACTER length",
                            ),
                        ));
                    }
                    let res = {
                        let env = self.const_env();
                        self.ctx.resolve_type_spec(ts, &env, span)
                    };
                    match res {
                        Ok(b) => {
                            if matches!(b, BaseType::Character(CharLen::Dynamic))
                                && let TypeSpec::Character {
                                    len: Some(CharLenSpec::Expr(le)),
                                    ..
                                } = ts
                            {
                                ac_char_len = Some(Box::new(
                                    self.lower_scalar_int_index(le, "array constructor CHARACTER length"),
                                ));
                            }
                            Some(b)
                        }
                        Err(e) => {
                            self.ctx.errors.push(e);
                            None
                        }
                    }
                });
                let mut hitems = Vec::with_capacity(items.len());
                let mut elem_base = explicit_base;
                let mut const_count: Option<i64> = Some(0);
                for it in items {
                    let (hit, b, cnt) = self.lower_ac_item(it);
                    if let Some(eb) = explicit_base {
                        if !const_base_assignable(b, eb, &self.ctx.types) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("incompatible element type in array constructor"),
                            ));
                        }
                        elem_base = Some(eb);
                    } else if let Some(prev) = elem_base {
                        if !ac_bases_compatible(prev, b, &self.ctx.types) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("incompatible element types in array constructor"),
                            ));
                        }
                        elem_base = Some(promote_ac_base(prev, b));
                    } else {
                        elem_base = Some(b);
                    }
                    const_count = match (const_count, cnt) {
                        (Some(a), Some(c)) => a.checked_add(c),
                        _ => None,
                    };
                    hitems.push(hit);
                }
                if type_spec.is_none() && items.is_empty() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("empty array constructor requires a type-spec"),
                    ));
                }
                let eb = elem_base.unwrap_or(BaseType::Integer(self.ctx.opts.default_int_kind));
                let sdim = match const_count {
                    Some(n) => StaticDim::Const { lower: 1, upper: n },
                    None => StaticDim::Dynamic {
                        lower_const: Some(1),
                    },
                };
                HirExpr::new(
                    FType {
                        base: eb,
                        array: Some(ArrayType {
                            kind: ArrayKind::Explicit,
                            dims: alloc::vec![sdim],
                        }),
                    },
                    HirExprKind::ArrayCtor {
                        items: hitems,
                        char_len: ac_char_len,
                    },
                    span,
                )
            }
            ExprKind::CallOrIndex { base, args } => self.lower_call_or_index(base, args, span),
        }
    }

    pub(super) fn lower_ac_item(
        &mut self,
        item: &ArrayCtorItem,
    ) -> (HirArrayCtorItem, BaseType, Option<i64>) {
        match item {
            ArrayCtorItem::Expr(e) => {
                let he = self.lower_expr(e);
                self.reject_null_expr(&he, "array constructor");
                self.reject_assumed_size(&he, "array constructor");
                let bt = he.ty.base;
                if bt == BaseType::Procedure {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from("procedure entity cannot appear in an array constructor"),
                    ));
                }
                let cnt = if let Some(arr) = &he.ty.array {
                    arr.const_len().map(|n| n as i64)
                } else {
                    Some(1)
                };
                (HirArrayCtorItem::Expr(he), bt, cnt)
            }
            ArrayCtorItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                // Evaluate loop bounds in outer scope, then bind construct-local implied-DO index.
                let vb = match self.var_types.get(var) {
                    Some(ft) if ft.is_scalar() && ft.base.is_integer() => ft.base,
                    Some(_) => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            start.span,
                            format!(
                                "array constructor implied-DO index `{var}` must be a scalar INTEGER"
                            ),
                        ));
                        BaseType::Integer(self.ctx.opts.default_int_kind)
                    }
                    None => match implicit_type_of(&self.implicit, var) {
                        Some(bt) if bt.is_integer() => bt,
                        Some(_) => {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                start.span,
                                format!(
                                    "array constructor implied-DO index `{var}` must be a scalar INTEGER"
                                ),
                            ));
                            BaseType::Integer(self.ctx.opts.default_int_kind)
                        }
                        None => BaseType::Integer(self.ctx.opts.default_int_kind),
                    },
                };
                let hs = Self::coerce_expr_base(
                    self.lower_scalar_int_index(start, "array constructor implied-DO bound"),
                    vb,
                );
                let he = Self::coerce_expr_base(
                    self.lower_scalar_int_index(end, "array constructor implied-DO bound"),
                    vb,
                );
                let hst = step.as_ref().map(|e| {
                    self.lower_step_expr(e, vb, false, "array constructor implied-DO stride")
                });
                let mut shadowed = ConstructVarShadow::new();
                let lid = self.bind_construct_loop_var(var, vb, "__ac_do", &mut shadowed);
                let mut sub_items = Vec::new();
                let mut bt: Option<BaseType> = None;
                let mut inner_cnt = Some(0i64);
                for it in items {
                    let (hi, b, c) = self.lower_ac_item(it);
                    if let Some(prev) = bt {
                        if !ac_bases_compatible(prev, b, &self.ctx.types) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                start.span,
                                String::from("incompatible element types in array constructor"),
                            ));
                        }
                        bt = Some(promote_ac_base(prev, b));
                    } else {
                        bt = Some(b);
                    }
                    inner_cnt = match (inner_cnt, c) {
                        (Some(a), Some(c)) => a.checked_add(c),
                        _ => None,
                    };
                    sub_items.push(hi);
                }
                self.restore_construct_loop_vars(shadowed);
                let bt = bt.unwrap_or(BaseType::INT4);
                let trips = match (&hs.kind, &he.kind, &hst) {
                    (
                        HirExprKind::Const(ConstVal::Int(lo, _)),
                        HirExprKind::Const(ConstVal::Int(hi, _)),
                        None,
                    ) => triplet_count(*lo, *hi, 1),
                    (
                        HirExprKind::Const(ConstVal::Int(lo, _)),
                        HirExprKind::Const(ConstVal::Int(hi, _)),
                        Some(HirExpr {
                            kind: HirExprKind::Const(ConstVal::Int(st, _)),
                            ..
                        }),
                    ) => triplet_count(*lo, *hi, *st),
                    _ => None,
                };
                let total = match (trips, inner_cnt) {
                    (Some(t), Some(c)) => t.checked_mul(c),
                    _ => None,
                };
                (
                    HirArrayCtorItem::ImpliedDo {
                        items: sub_items,
                        var: lid,
                        start: hs,
                        end: he,
                        step: hst,
                    },
                    bt,
                    total,
                )
            }
        }
    }

    pub(super) fn lower_binary(
        &mut self,
        op: &BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> HirExpr {
        let mut hl = self.lower_expr(lhs);
        let mut hr = self.lower_expr(rhs);
        let lhs_null = self.reject_null_expr(&hl, "binary expression");
        let rhs_null = self.reject_null_expr(&hr, "binary expression");
        if lhs_null || rhs_null {
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        self.reject_assumed_size(&hl, "binary expression");
        self.reject_assumed_size(&hr, "binary expression");

        // Check defined operator overload for user-defined ops or derived-type operands.
        let op_sym = match op {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Power => "**",
            BinaryOp::Concat => "//",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "/=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::And => ".and.",
            BinaryOp::Or => ".or.",
            BinaryOp::Eqv => ".eqv.",
            BinaryOp::Neqv => ".neqv.",
            BinaryOp::Defined(s) => s.as_str(),
        };
        let is_intr_op = is_intrinsic_binary_op(op, hl.ty.base, hr.ty.base);
        let ranks_conform = !hl.ty.is_array() || !hr.ty.is_array() || hl.ty.rank() == hr.ty.rank();
        if !is_intr_op || !ranks_conform {
            let lookup = if matches!(op, BinaryOp::Defined(_)) {
                format!(".{op_sym}.")
            } else {
                String::from(op_sym)
            };
            if let Some(sig) = self.resolve_defined_operator(&lookup, &[&hl.ty, &hr.ty]) {
                let callee = self.callee_from_sig(&sig);
                let l_paren = expr_has_paren_in_designator(lhs);
                let r_paren = expr_has_paren_in_designator(rhs);
                let args = self.marshal_explicit_args(
                    &sig,
                    &[(None, hl, l_paren), (None, hr, r_paren)],
                    span,
                );
                let ret_ty = elemental_ret_type(&sig, &args);
                return HirExpr::new(
                    ret_ty,
                    HirExprKind::Call {
                        callee,
                        args,
                        is_elemental: sig.is_elemental,
                        ret_is_pointer: sig.ret_is_pointer,
                        ret_is_allocatable: sig.ret_is_allocatable,
                    },
                    span,
                );
            }
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                if is_intr_op && !ranks_conform {
                    String::from("incompatible array ranks in binary operation")
                } else {
                    format!("no matching operator `{lookup}` for operand types")
                },
            ));
            let is_logical_res = matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::And
                    | BinaryOp::Or
                    | BinaryOp::Eqv
                    | BinaryOp::Neqv
            );
            return if is_logical_res {
                HirExpr::new(
                    FType::scalar(BaseType::LOGICAL4),
                    HirExprKind::Const(ConstVal::Logical(false, 4)),
                    span,
                )
            } else {
                HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                )
            };
        }

        let res_array = combine_array_shapes(hl.ty.array.as_ref(), hr.ty.array.as_ref());

        match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                let common = BaseType::promote_numeric(hl.ty.base, hr.ty.base);
                hl = Self::coerce_expr_base(hl, common);
                hr = Self::coerce_expr_base(hr, common);
                HirExpr::new(
                    FType {
                        base: common,
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: op.clone(),
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::Power => {
                // Keep integer exponent un-promoted when raising real/complex to an integer!
                let res_base = if (hl.ty.base.is_real() || hl.ty.base.is_complex())
                    && hr.ty.base.is_integer()
                {
                    hl.ty.base
                } else {
                    let common = BaseType::promote_numeric(hl.ty.base, hr.ty.base);
                    hl = Self::coerce_expr_base(hl, common);
                    hr = Self::coerce_expr_base(hr, common);
                    common
                };
                HirExpr::new(
                    FType {
                        base: res_base,
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: BinaryOp::Power,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::Concat => {
                let cl = match (hl.ty.base, hr.ty.base) {
                    (
                        BaseType::Character(CharLen::Const(a)),
                        BaseType::Character(CharLen::Const(b)),
                    ) => a
                        .checked_add(b)
                        .filter(|&n| n <= 1_048_576)
                        .map_or(CharLen::Dynamic, CharLen::Const),
                    _ => CharLen::Dynamic,
                };
                HirExpr::new(
                    FType {
                        base: BaseType::Character(cl),
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: BinaryOp::Concat,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::Eq
            | BinaryOp::Ne
            | BinaryOp::Lt
            | BinaryOp::Le
            | BinaryOp::Gt
            | BinaryOp::Ge => {
                if hl.ty.base.is_numeric() && hr.ty.base.is_numeric() {
                    let common = BaseType::promote_numeric(hl.ty.base, hr.ty.base);
                    hl = Self::coerce_expr_base(hl, common);
                    hr = Self::coerce_expr_base(hr, common);
                }
                HirExpr::new(
                    FType {
                        base: BaseType::LOGICAL4,
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: op.clone(),
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::And | BinaryOp::Or | BinaryOp::Eqv | BinaryOp::Neqv => {
                let k = match (hl.ty.base, hr.ty.base) {
                    (BaseType::Logical(a), BaseType::Logical(b)) => a.max(b),
                    _ => 4,
                };
                HirExpr::new(
                    FType {
                        base: BaseType::Logical(k),
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: op.clone(),
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::Defined(_) => unreachable!(),
        }
    }

    pub(super) fn lower_call_or_index(
        &mut self,
        base: &Expr,
        args: &[CallArg],
        span: Span,
    ) -> HirExpr {
        // Non-variable base (e.g. `obj%arr(i)` or `a(i)(j:k)`): always indexing or substring.
        let ExprKind::Var(name) = &base.kind else {
            let hb = self.lower_expr(base);
            return self.lower_indexing_or_substring(hb, args, span);
        };

        // 1. Statement function inline expansion (pre-lowered in defining scope; guarded against cycles).
        const MAX_STMT_FN_EXPANSIONS: usize = 4096;
        if self.expanding_stmt_fns.contains(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("recursive statement function `{name}` is not allowed"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        let sf_opt = if let Some(sf) = self.stmt_funcs.get(name).cloned() {
            Some(sf)
        } else if self.is_visible_stmt_func(name)
            && let Some(hsf) = self
                .host
                .as_deref()
                .and_then(|h| h.host_stmt_funcs.get(name).cloned())
        {
            let remapped_body = self.remap_host_sf_expr(&hsf.body, &BTreeMap::new());
            Some(StmtFuncDef {
                param_types: hsf.param_types,
                body: remapped_body,
            })
        } else {
            None
        };
        if let Some(sf) = sf_opt {
            if args.len() != sf.param_types.len() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "statement function `{name}` expects {} argument(s), got {}",
                        sf.param_types.len(),
                        args.len()
                    ),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            self.stmt_fn_expansions += 1;
            if self.stmt_fn_expansions > MAX_STMT_FN_EXPANSIONS {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("statement function `{name}` expansion limit exceeded"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            let mut subst_args: Vec<HirExpr> = Vec::with_capacity(sf.param_types.len());
            let mut stmt_fn_arg_err = false;
            for (&p_base, a) in sf.param_types.iter().zip(args.iter()) {
                match a {
                    CallArg::Value {
                        keyword: None,
                        expr,
                    } => {
                        let ha = self.lower_expr(expr);
                        if self.reject_null_expr(&ha, "statement function argument") {
                            stmt_fn_arg_err = true;
                        } else if !ha.ty.is_scalar() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "statement function `{name}` actual argument must be scalar"
                                ),
                            ));
                            stmt_fn_arg_err = true;
                        } else if base_types_compatible(p_base, ha.ty.base, &self.ctx.types) {
                            let coerced = if let BaseType::Character(CharLen::Const(plen)) = p_base
                            {
                                resize_char_expr(ha, plen, expr.span)
                            } else {
                                ha
                            };
                            subst_args.push(coerced);
                        } else if (p_base.is_numeric() && ha.ty.base.is_numeric())
                            || (p_base.is_logical() && ha.ty.base.is_logical())
                        {
                            subst_args.push(Self::coerce_expr_base(ha, p_base));
                        } else {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "incompatible actual argument type for statement function `{name}`"
                                ),
                            ));
                            stmt_fn_arg_err = true;
                        }
                    }
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!(
                                "keyword argument `{kw}` is not valid in statement function `{name}`"
                            ),
                        ));
                        stmt_fn_arg_err = true;
                    }
                    CallArg::Triplet { .. } => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "subscript triplet is not a valid argument to statement function `{name}`"
                            ),
                        ));
                        stmt_fn_arg_err = true;
                    }
                    CallArg::AltReturn(_) => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "alternate-return specifier is not valid in statement function `{name}`"
                            ),
                        ));
                        stmt_fn_arg_err = true;
                    }
                }
            }
            if stmt_fn_arg_err {
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            let Some(expanded) = substitute_hir_expr(
                &sf.body,
                &subst_args,
                &mut self.locals,
                &mut self.ctx.next_anon_id,
                &mut self.stmt_fn_node_budget,
            ) else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("statement function `{name}` expansion exceeds size limit"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            };
            return expanded;
        }

        // 2. Constant array indexing (`PARAM_ARR(i)`), unless shadowed by a local variable.
        if !self.local_map.contains_key(name)
            && let Some(cv) = self.constants.get(name).cloned()
        {
            let ty = cv.ftype();
            let hb = HirExpr::new(ty, HirExprKind::Const(cv), base.span);
            return self.lower_indexing_or_substring(hb, args, span);
        }

        // 3. Declared variable (local, host, or module):
        //    - If array -> array indexing or section.
        //    - If scalar CHARACTER with single triplet -> substring `s(i:j)`.
        //    - If scalar Procedure dummy -> indirect function call.
        let arg_refs: Vec<&CallArg> = args.iter().collect();
        let skip_host_var_for_proc = !self.local_map.contains_key(name)
            && !self.mod_vars.contains_key(name)
            && self.visible_procs.contains_key(name)
            && self.host.as_deref().is_some_and(|h| {
                h.host_local_map.get(name).is_some_and(|&hlid| {
                    let hloc = &h.host_locals[hlid.0 as usize];
                    !hloc.ty.is_array()
                        && hloc.ty.base != BaseType::Procedure
                        && !(hloc.ty.base.is_character()
                            && args.len() == 1
                            && matches!(args[0], CallArg::Triplet { .. }))
                })
            });
        let mut fallback_ret: Option<FType> = None;
        if !skip_host_var_for_proc && let Some(hb) = self.try_lookup_existing_var(name, base.span) {
            if hb.ty.is_array() {
                return self.lower_indexing_or_substring(hb, args, span);
            }
            if hb.ty.base.is_character()
                && args.len() == 1
                && matches!(args[0], CallArg::Triplet { .. })
            {
                return self.lower_indexing_or_substring(hb, args, span);
            }
            if hb.ty.base == BaseType::Procedure {
                let callee = match hb.kind {
                    HirExprKind::Local(lid) if !self.locals[lid.0 as usize].is_pointer => {
                        Some(HirCallee::DummyProc(lid))
                    }
                    HirExprKind::Local(_) | HirExprKind::Global(_) => {
                        Some(HirCallee::ProcPtr(Box::new(hb.clone())))
                    }
                    _ => None,
                };
                if let Some(callee) = callee {
                    let sig_opt = self.visible_procs.get(name).cloned();
                    if sig_opt
                        .as_ref()
                        .is_some_and(|s| s.kind == SubprogramKind::Subroutine)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("cannot call subroutine `{name}` as a function"),
                        ));
                        return HirExpr::new(
                            FType::scalar(BaseType::INT4),
                            HirExprKind::Const(ConstVal::Int(0, 4)),
                            span,
                        );
                    }
                    let hargs = if let Some(ref sig) = sig_opt
                        && sig.has_explicit_interface
                    {
                        self.lower_and_marshal_call_args(sig, &arg_refs, span)
                    } else {
                        self.marshal_implicit_args(&arg_refs, span)
                    };
                    let ret_is_pointer = sig_opt.as_ref().is_some_and(|s| s.ret_is_pointer);
                    let ret_is_allocatable = sig_opt.as_ref().is_some_and(|s| s.ret_is_allocatable);
                    let ret_ty = sig_opt
                        .map(|s| s.ret_type)
                        .or_else(|| {
                            self.var_types
                                .get(name)
                                .filter(|t| t.base != BaseType::Procedure)
                                .cloned()
                        })
                        .unwrap_or_else(|| {
                            let bt = match implicit_type_of(&self.implicit, name) {
                                Some(bt) => bt,
                                None => {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        span,
                                        format!(
                                            "undeclared function `{name}` (IMPLICIT NONE is active)"
                                        ),
                                    ));
                                    BaseType::Real(self.ctx.opts.default_real_kind)
                                }
                            };
                            FType::scalar(bt)
                        });
                    return HirExpr::new(
                        ret_ty,
                        HirExprKind::Call {
                            callee,
                            args: hargs,
                            is_elemental: false,
                            ret_is_pointer,
                            ret_is_allocatable,
                        },
                        span,
                    );
                }
            }
            // Note: recursive or generic call to enclosing function `f(...)` when `f` has no RESULT clause!
            let self_generic_fallthrough = name == &self.proc_name
                && self.proc_kind == SubprogramKind::Function
                && self.generics.contains_key(name);
            if name == &self.proc_name
                && self.proc_kind == SubprogramKind::Function
                && !self_generic_fallthrough
                && let Some(sig) = self.visible_procs.get(name).cloned()
            {
                let bound = self.lower_and_marshal_call_args(&sig, &arg_refs, span);
                let ret_ty = elemental_ret_type(&sig, &bound);
                return HirExpr::new(
                    ret_ty,
                    HirExprKind::Call {
                        callee: HirCallee::Proc(self.proc_id),
                        args: bound,
                        is_elemental: sig.is_elemental,
                        ret_is_pointer: sig.ret_is_pointer,
                        ret_is_allocatable: sig.ret_is_allocatable,
                    },
                    span,
                );
            }
            // Unassigned uninitialized local scalar typed like an F77 intrinsic/external
            // (`DOUBLE PRECISION DSQRT`, `INTEGER KIND`, `DOUBLE PRECISION DDOT`): record declared
            // return type and fall through; all other scalar variables cannot be subscripted.
            let allow_f77_fn_fallthrough = !self.assigned_vars.contains(name)
                && !self.init_exprs_map.contains_key(name)
                && !self.saved_vars.contains(name)
                && !self.is_func_result_name(name)
                && matches!(
                    hb.kind,
                    HirExprKind::Local(lid) if {
                        let loc = &self.locals[lid.0 as usize];
                        !loc.is_allocatable
                            && !loc.is_pointer
                            && !loc.is_block_scoped
                            && (matches!(loc.storage, LocalStorage::Stack)
                                || (self.save_all
                                    && matches!(loc.storage, LocalStorage::Global(_))))
                    }
                );
            if allow_f77_fn_fallthrough {
                fallback_ret = Some(hb.ty);
            } else if !self_generic_fallthrough {
                return self.lower_indexing_or_substring(hb, args, span);
            }
        }

        // 4. Generic INTERFACE overload (checked before derived-type constructor for F2003
        //    generic constructors overloading a derived type name).
        if let Some(cands) = self.generics.get(name).cloned() {
            let err_mark = self.ctx.errors.len();
            let lowered_vals: Vec<(Option<String>, HirExpr, bool)> = args
                .iter()
                .map(|a| self.lower_call_arg_expr(a, false, span))
                .collect();
            if let Some(sig) =
                self.select_overload(&cands, &lowered_vals, SubprogramKind::Function, None)
            {
                let callee = self.callee_from_sig(&sig);
                let bound = self.marshal_explicit_args(&sig, &lowered_vals, span);
                let ret_ty = elemental_ret_type(&sig, &bound);
                return HirExpr::new(
                    ret_ty,
                    HirExprKind::Call {
                        callee,
                        args: bound,
                        is_elemental: sig.is_elemental,
                        ret_is_pointer: sig.ret_is_pointer,
                        ret_is_allocatable: sig.ret_is_allocatable,
                    },
                    span,
                );
            }
            let intr_target = self
                .intrinsic_names
                .get(name)
                .map(String::as_str)
                .unwrap_or(name);
            if !self.derived_map.contains_key(name)
                && !self.visible_procs.get(name).is_some_and(|s| !s.is_abstract)
                && (self.external_names.contains_key(name)
                    || (!is_compile_time_inquiry(intr_target)
                        && lookup_intrinsic_fn(intr_target).is_none()))
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("no matching specific function in generic INTERFACE `{name}`"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            self.ctx.errors.truncate(err_mark);
        }

        // 5. Derived-type structure constructor `Vec3(x, y, z)`.
        if let Some(&did) = self.derived_map.get(name) {
            let dt = self.ctx.types.get_derived(did).clone();
            if dt.size > MAX_STATIC_OBJECT_BYTES {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("derived type `{}` size exceeds limit", dt.name),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            let mut field_exprs: Vec<Option<(HirExpr, bool)>> = alloc::vec![None; dt.fields.len()];
            let mut pos = 0usize;
            let mut seen_kw = false;
            for a in args {
                let CallArg::Value { keyword, expr } = a else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("invalid argument in `{}` structure constructor", dt.name),
                    ));
                    continue;
                };
                let is_paren = expr_has_paren_in_designator(expr);
                if let Some(kw) = keyword {
                    seen_kw = true;
                    if let Some((fi, f)) = dt.find_field(kw) {
                        let he = if f.is_pointer && f.ty.base == BaseType::Procedure {
                            self.lower_pointer_rhs(f.ty.base, expr)
                        } else {
                            self.lower_expr(expr)
                        };
                        if field_exprs[fi].is_some() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "duplicate component `{kw}` in `{}` structure constructor",
                                    dt.name
                                ),
                            ));
                        } else {
                            field_exprs[fi] = Some((he, is_paren));
                        }
                    } else {
                        let _ = self.lower_expr(expr);
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!("derived type `{}` has no component `{kw}`", dt.name),
                        ));
                    }
                } else if seen_kw {
                    let _ = self.lower_expr(expr);
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!(
                            "positional argument after keyword argument in `{}` structure constructor",
                            dt.name
                        ),
                    ));
                } else if pos < field_exprs.len() {
                    let f = &dt.fields[pos];
                    let he = if f.is_pointer && f.ty.base == BaseType::Procedure {
                        self.lower_pointer_rhs(f.ty.base, expr)
                    } else {
                        self.lower_expr(expr)
                    };
                    if field_exprs[pos].is_some() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!(
                                "duplicate component `{}` in `{}` structure constructor",
                                f.name, dt.name
                            ),
                        ));
                    } else {
                        field_exprs[pos] = Some((he, is_paren));
                    }
                    pos += 1;
                } else {
                    let _ = self.lower_expr(expr);
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("too many arguments in `{}` structure constructor", dt.name),
                    ));
                }
            }
            let resolved: Vec<HirExpr> = field_exprs
                .into_iter()
                .zip(dt.fields.iter())
                .map(|(opt, f)| match opt {
                    Some((e, is_paren)) => {
                        if is_null_intrinsic(&e) {
                            if is_paren {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    String::from(
                                        "parenthesized NULL() is not valid in structure constructor",
                                    ),
                                ));
                            }
                            if !f.is_pointer && !f.is_allocatable {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    format!(
                                        "NULL() cannot initialize non-POINTER/non-ALLOCATABLE component `{}`",
                                        f.name
                                    ),
                                ));
                            } else if !is_moldless_null_intrinsic(&e) {
                                if !base_types_compatible(f.ty.base, e.ty.base, &self.ctx.types)
                                    || !char_const_lens_match(f.ty.base, e.ty.base)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        format!(
                                            "incompatible NULL(MOLD) type for component `{}` in `{}` structure constructor",
                                            f.name, dt.name
                                        ),
                                    ));
                                }
                                if e.ty.rank() != f.ty.rank() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        format!(
                                            "incompatible NULL(MOLD) rank ({}) for component `{}` (rank {}) in `{}` structure constructor",
                                            e.ty.rank(),
                                            f.name,
                                            f.ty.rank(),
                                            dt.name
                                        ),
                                    ));
                                }
                            }
                            e
                        } else {
                            self.reject_assumed_size(&e, "structure constructor");
                            let base_ok = if f.is_pointer {
                                base_types_compatible(f.ty.base, e.ty.base, &self.ctx.types)
                                    && char_const_lens_match(f.ty.base, e.ty.base)
                            } else {
                                const_base_assignable(e.ty.base, f.ty.base, &self.ctx.types)
                            };
                            if !base_ok {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    format!(
                                        "incompatible type for component `{}` in `{}` structure constructor",
                                        f.name, dt.name
                                    ),
                                ));
                            }
                            let rank_ok = if f.is_pointer || (f.is_allocatable && f.ty.is_array()) {
                                e.ty.rank() == f.ty.rank()
                            } else {
                                !e.ty.is_array() || e.ty.rank() == f.ty.rank()
                            };
                            if !rank_ok {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    format!(
                                        "incompatible rank ({}) for component `{}` (rank {}) in `{}` structure constructor",
                                        e.ty.rank(),
                                        f.name,
                                        f.ty.rank(),
                                        dt.name
                                    ),
                                ));
                            }
                            if f.is_pointer {
                                self.validate_pointer_target(
                                    f.ty.base,
                                    &e,
                                    is_paren,
                                    e.span,
                                    "structure constructor pointer component",
                                );
                            }
                            if !f.is_pointer
                                && !f.is_allocatable
                                && ((f.ty.base.is_numeric() && e.ty.base.is_numeric())
                                    || (f.ty.base.is_logical() && e.ty.base.is_logical()))
                            {
                                Self::coerce_expr_base(e, f.ty.base)
                            } else {
                                e
                            }
                        }
                    }
                    None => {
                        let (ft, cv) = if f.is_allocatable {
                            (f.ty.clone(), ConstVal::Null)
                        } else if let Some(def) = &f.default_init {
                            if f.is_pointer {
                                (f.ty.clone(), ConstVal::Null)
                            } else {
                                (def.ftype(), def.clone())
                            }
                        } else if !f.is_pointer
                            && let Some(def) = default_const_for_type(&f.ty, &self.ctx.types)
                        {
                            (def.ftype(), def)
                        } else {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "missing value for component `{}` in `{}` structure constructor",
                                    f.name, dt.name
                                ),
                            ));
                            if f.is_pointer {
                                (f.ty.clone(), ConstVal::Null)
                            } else {
                                let cv = zero_const_for_type(&f.ty, &self.ctx.types);
                                (cv.ftype(), cv)
                            }
                        };
                        HirExpr::new(ft, HirExprKind::Const(cv), span)
                    }
                })
                .collect();
            return HirExpr::new(
                FType::scalar(BaseType::Derived(did)),
                HirExprKind::StructCtor {
                    derived_id: did,
                    fields: resolved,
                },
                span,
            );
        }

        // 6. Visible module/internal/interface procedure.
        if let Some(sig) = self.visible_procs.get(name).cloned() {
            if sig.is_abstract {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot call abstract interface `{name}`"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            if sig.kind == SubprogramKind::Subroutine {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot call subroutine `{name}` as a function"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            let callee = self.callee_from_sig(&sig);
            let bound = self.lower_and_marshal_call_args(&sig, &arg_refs, span);
            let ret_ty = elemental_ret_type(&sig, &bound);
            return HirExpr::new(
                ret_ty,
                HirExprKind::Call {
                    callee,
                    args: bound,
                    is_elemental: sig.is_elemental,
                    ret_is_pointer: sig.ret_is_pointer,
                    ret_is_allocatable: sig.ret_is_allocatable,
                },
                span,
            );
        }

        if self.is_main_program_name(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("program name `{name}` cannot be called or indexed"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }

        // 7. Compile-time inquiry intrinsics (`KIND`, `HUGE`, `EPSILON`, `SELECTED_REAL_KIND`, ...).
        let intr_target = self
            .intrinsic_names
            .get(name)
            .cloned()
            .unwrap_or_else(|| String::from(name));
        let ext_target = self
            .external_names
            .get(name)
            .map(|i| i.target.as_str())
            .unwrap_or(name);
        let prefer_defined_ext =
            fallback_ret.is_some() && self.ctx.defined_ext_procs.contains_key(ext_target);
        if !self.external_names.contains_key(name)
            && !prefer_defined_ext
            && is_compile_time_inquiry(&intr_target)
        {
            let cv = self.eval_inquiry_intrinsic(&intr_target, args, span);
            return HirExpr::new(cv.ftype(), HirExprKind::Const(cv), span);
        }

        // 8. Standard intrinsic functions (unless explicitly declared EXTERNAL).
        if !self.external_names.contains_key(name)
            && !prefer_defined_ext
            && let Some(ispec) = lookup_intrinsic_fn(&intr_target)
        {
            return self.lower_intrinsic_fn(&intr_target, ispec, args, span);
        }

        if self.intrinsic_names.contains_key(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("intrinsic `{name}` is not a function"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }

        // 9. Known external function or implicit F77 external function call.
        let declared_ret = self.var_types.get(name).cloned().or(fallback_ret);
        self.lower_external_fn_call(name, declared_ret, args, span)
    }

    pub(super) fn try_lookup_existing_var(&mut self, name: &str, span: Span) -> Option<HirExpr> {
        if let Some(&lid) = self.local_map.get(name) {
            let ty = self.locals[lid.0 as usize].ty.clone();
            return Some(HirExpr::new(ty, HirExprKind::Local(lid), span));
        }
        if let Some(mv) = self.mod_vars.get(name).cloned()
            && let Some(gid) = mv.global_id
        {
            return Some(HirExpr::new(mv.ty, HirExprKind::Global(gid), span));
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(hlid) = self
                .host
                .as_deref()
                .and_then(|h| h.host_local_map.get(name).copied())
        {
            let lid = self.capture_host_local(hlid, true);
            let ty = self.locals[lid.0 as usize].ty.clone();
            return Some(HirExpr::new(ty, HirExprKind::Local(lid), span));
        }
        None
    }

    pub(super) fn lower_indexing_or_substring(
        &mut self,
        base: HirExpr,
        args: &[CallArg],
        span: Span,
    ) -> HirExpr {
        if self.reject_null_expr(&base, "subscript expression") {
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        if matches!(base.kind, HirExprKind::Substring { .. }) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("cannot subscript or slice a CHARACTER substring"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        // Scalar CHARACTER substring `s(i:j)` or scalar-char component of array `pts(:)%s(i:j)`.
        let is_scalar_comp_of_array = matches!(
            &base.kind,
            HirExprKind::Field {
                base: fb,
                derived_id,
                field_idx,
            } if fb.ty.is_array()
                && self.ctx.types.get_derived(*derived_id).fields[*field_idx]
                    .ty
                    .is_scalar()
        );
        if base.ty.base.is_character()
            && args.len() == 1
            && let CallArg::Triplet { start, end, stride } = &args[0]
            && (base.ty.is_scalar() || is_scalar_comp_of_array)
        {
            if stride.is_some() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("CHARACTER substring cannot have a stride"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::Character(CharLen::Const(0))),
                    HirExprKind::Const(ConstVal::Char(Vec::new())),
                    span,
                );
            }
            let hs = start
                .as_ref()
                .map(|e| Box::new(self.lower_scalar_int_index(e, "substring bound")));
            let he = end
                .as_ref()
                .map(|e| Box::new(self.lower_scalar_int_index(e, "substring bound")));
            let cl = infer_substring_len(&base.ty.base, hs.as_deref(), he.as_deref());
            return HirExpr::new(
                FType {
                    base: BaseType::Character(cl),
                    array: base.ty.array.clone(),
                },
                HirExprKind::Substring {
                    base: Box::new(base),
                    start: hs,
                    end: he,
                },
                span,
            );
        }

        if !base.ty.is_array() || is_scalar_comp_of_array {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("cannot subscript non-array expression"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        if args.len() != base.ty.rank() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "wrong number of subscripts: expected {}, got {}",
                    base.ty.rank(),
                    args.len()
                ),
            ));
            return HirExpr::new(
                FType::scalar(base.ty.base),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }

        let mut is_section = false;
        let mut subscripts = Vec::with_capacity(args.len());
        let mut result_dims = Vec::new();
        for (dim_idx, a) in args.iter().enumerate() {
            let base_const_dim = base
                .ty
                .array
                .as_ref()
                .and_then(|arr| arr.dims.get(dim_idx))
                .and_then(|d| match d {
                    StaticDim::Const { lower, upper } => Some((*lower, *upper)),
                    _ => None,
                });
            let base_is_empty = base_const_dim.is_some_and(|(blo, bhi)| blo > bhi);
            match a {
                CallArg::Value { keyword, expr } => {
                    if keyword.is_some() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            String::from("keyword argument is not valid in an array subscript"),
                        ));
                    }
                    let he = self.lower_expr(expr);
                    if self.reject_null_expr(&he, "array subscript") {
                        subscripts.push(HirSubscript::Scalar(HirExpr::new(
                            FType::scalar(BaseType::INT8),
                            HirExprKind::Const(ConstVal::Int(1, 8)),
                            expr.span,
                        )));
                    } else if he.ty.is_array() {
                        self.reject_assumed_size(&he, "vector subscript");
                        if he.ty.rank() != 1 {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                String::from("vector subscript must be a rank-1 array"),
                            ));
                        }
                        if !he.ty.base.is_integer() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                String::from("vector subscript must have INTEGER type"),
                            ));
                        }
                        is_section = true;
                        let ext = if base_is_empty {
                            StaticDim::Const { lower: 1, upper: 0 }
                        } else {
                            he.ty
                                .array
                                .as_ref()
                                .and_then(|arr| arr.dims.first())
                                .and_then(|d| d.const_extent())
                                .map_or(
                                    StaticDim::Dynamic {
                                        lower_const: Some(1),
                                    },
                                    |n| StaticDim::Const { lower: 1, upper: n },
                                )
                        };
                        result_dims.push(ext);
                        subscripts.push(HirSubscript::Vector(he));
                    } else if !he.ty.base.is_integer() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            String::from("array subscript must have INTEGER type"),
                        ));
                        subscripts.push(HirSubscript::Scalar(HirExpr::new(
                            FType::scalar(BaseType::INT8),
                            HirExprKind::Const(ConstVal::Int(1, 8)),
                            expr.span,
                        )));
                    } else {
                        subscripts.push(HirSubscript::Scalar(Self::coerce_expr_base(
                            he,
                            BaseType::INT8,
                        )));
                    }
                }
                CallArg::Triplet { start, end, stride } => {
                    is_section = true;
                    if base.ty.is_assumed_size() && dim_idx + 1 == base.ty.rank() && end.is_none() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from(
                                "subscript triplet on last dimension of assumed-size array must specify an upper bound",
                            ),
                        ));
                    }
                    let hs = start.as_ref().map(|e| {
                        Box::new(self.lower_scalar_int_index(e, "subscript triplet bound"))
                    });
                    let he = end.as_ref().map(|e| {
                        Box::new(self.lower_scalar_int_index(e, "subscript triplet bound"))
                    });
                    let hst = stride.as_ref().map(|e| {
                        Box::new(self.lower_step_expr(
                            e,
                            BaseType::INT8,
                            false,
                            "subscript triplet stride",
                        ))
                    });
                    let const_i64 = |e: &HirExpr| -> Option<i64> {
                        if let HirExprKind::Const(cv) = &e.kind {
                            cv.as_i64()
                        } else {
                            None
                        }
                    };
                    let st_c = match (&hst, stride.as_deref()) {
                        (None, _) => Some(1i64),
                        (Some(e), raw) => const_i64(e).or_else(|| {
                            raw.and_then(|re| {
                                let env = self.const_env();
                                eval_const_expr(re, &env).and_then(|v| v.as_i64())
                            })
                        }),
                    };
                    let lo_c = match (&hs, base_const_dim) {
                        (Some(e), _) => const_i64(e),
                        (None, Some((blo, _))) => Some(blo),
                        _ => None,
                    };
                    let hi_c = match (&he, base_const_dim) {
                        (Some(e), _) => const_i64(e),
                        (None, Some((_, bhi))) => Some(bhi),
                        _ => None,
                    };
                    let sec_dim = triplet_static_dim(base_is_empty, lo_c, hi_c, st_c);
                    result_dims.push(sec_dim);
                    subscripts.push(HirSubscript::Triplet {
                        start: hs,
                        end: he,
                        stride: hst,
                    });
                }
                CallArg::AltReturn(_) => {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("invalid alternate-return specifier in array subscript"),
                    ));
                    subscripts.push(HirSubscript::Scalar(HirExpr::new(
                        FType::scalar(BaseType::INT8),
                        HirExprKind::Const(ConstVal::Int(1, 8)),
                        span,
                    )));
                }
            }
        }

        if is_section {
            HirExpr::new(
                FType {
                    base: base.ty.base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: result_dims,
                    }),
                },
                HirExprKind::ArraySection {
                    base: Box::new(base),
                    subscripts,
                },
                span,
            )
        } else {
            let indices: Vec<HirExpr> = subscripts
                .into_iter()
                .filter_map(|s| match s {
                    HirSubscript::Scalar(e) => Some(e),
                    _ => None,
                })
                .collect();
            HirExpr::new(
                FType::scalar(base.ty.base),
                HirExprKind::ArrayIndex {
                    base: Box::new(base),
                    indices,
                },
                span,
            )
        }
    }

    pub(super) fn lower_external_fn_call(
        &mut self,
        name: &str,
        declared_ret: Option<FType>,
        args: &[CallArg],
        span: Span,
    ) -> HirExpr {
        let arg_refs: Vec<&CallArg> = args.iter().collect();
        let ext_info = self.external_names.get(name).cloned();
        let ext_target = ext_info
            .as_ref()
            .map(|i| i.target.clone())
            .unwrap_or_else(|| String::from(name));
        let eff_ret = declared_ret.or_else(|| {
            ext_info
                .as_ref()
                .and_then(|i| i.implicit_ret.map(FType::scalar))
        });
        let ext_fixed_untyped = ext_info.as_ref().is_some_and(|i| i.fixed_implicit);
        if let Some(sig) = self.ctx.defined_ext_procs.get(&ext_target).cloned() {
            if sig.kind == SubprogramKind::Subroutine {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot call subroutine `{name}` as a function"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            if eff_ret.is_none()
                && (ext_fixed_untyped || implicit_type_of(&self.implicit, name).is_none())
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("undeclared function `{name}` (IMPLICIT NONE is active)"),
                ));
            }
            let callee = self.callee_from_sig(&sig);
            let hargs = self.lower_and_marshal_call_args(&sig, &arg_refs, span);
            let ret_ty = elemental_ret_type(&sig, &hargs);
            return HirExpr::new(
                ret_ty,
                HirExprKind::Call {
                    callee,
                    args: hargs,
                    is_elemental: sig.is_elemental,
                    ret_is_pointer: sig.ret_is_pointer,
                    ret_is_allocatable: sig.ret_is_allocatable,
                },
                span,
            );
        }

        let ret_ty = eff_ret.unwrap_or_else(|| {
            let bt = if ext_fixed_untyped {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("EXTERNAL procedure `{name}` has no IMPLICIT type"),
                ));
                BaseType::Real(self.ctx.opts.default_real_kind)
            } else {
                match implicit_type_of(&self.implicit, name) {
                    Some(bt) => bt,
                    None => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("undeclared function `{name}` (IMPLICIT NONE is active)"),
                        ));
                        BaseType::Real(self.ctx.opts.default_real_kind)
                    }
                }
            };
            FType::scalar(bt)
        });
        let link = format!("{ext_target}_");
        let eid = self
            .ctx
            .get_or_create_extern_proc(&link, ret_ty.clone(), false, false, false);
        let hargs = self.marshal_implicit_args(&arg_refs, span);
        HirExpr::new(
            ret_ty,
            HirExprKind::Call {
                callee: HirCallee::Extern(eid),
                args: hargs,
                is_elemental: false,
                ret_is_pointer: false,
                ret_is_allocatable: false,
            },
            span,
        )
    }

    pub(super) fn coerce_expr_base(expr: HirExpr, target_base: BaseType) -> HirExpr {
        if expr.ty.base == target_base {
            return expr;
        }
        // Fold scalar constants when coercion succeeds.
        if expr.ty.is_scalar()
            && let HirExprKind::Const(cv) = &expr.kind
            && let Ok(coerced) = try_coerce_scalar_const(cv.clone(), target_base, None)
        {
            return HirExpr::new(
                FType::scalar(target_base),
                HirExprKind::Const(coerced),
                expr.span,
            );
        }
        let sp = expr.span;
        let arr = expr.ty.array.clone();
        HirExpr::new(
            FType {
                base: target_base,
                array: arr,
            },
            HirExprKind::Cast {
                expr: Box::new(expr),
                target_base,
            },
            sp,
        )
    }

    // ---- I/O control & item lowering ----
}

pub(super) fn combine_array_shapes(
    a: Option<&ArrayType>,
    b: Option<&ArrayType>,
) -> Option<ArrayType> {
    match (a, b) {
        (None, None) => None,
        (Some(x), None) | (None, Some(x)) => Some(x.clone()),
        (Some(x), Some(y)) => {
            if x.const_len().is_some() {
                Some(x.clone())
            } else {
                Some(y.clone())
            }
        }
    }
}

pub(super) fn infer_substring_len(
    base: &BaseType,
    start: Option<&HirExpr>,
    end: Option<&HirExpr>,
) -> CharLen {
    let lo = match start {
        None => Some(1i64),
        Some(HirExpr {
            kind: HirExprKind::Const(ConstVal::Int(n, _)),
            ..
        }) => Some(*n),
        _ => None,
    };
    let hi = match end {
        None => match base {
            BaseType::Character(CharLen::Const(n)) => Some(*n as i64),
            _ => None,
        },
        Some(HirExpr {
            kind: HirExprKind::Const(ConstVal::Int(n, _)),
            ..
        }) => Some(*n),
        _ => None,
    };
    substring_char_len(lo, hi)
}

pub(super) fn is_null_intrinsic(e: &HirExpr) -> bool {
    matches!(
        e.kind,
        HirExprKind::IntrinsicCall {
            kind: IntrinsicFnKind::Null,
            ..
        }
    )
}

pub(super) fn is_moldless_null_intrinsic(e: &HirExpr) -> bool {
    matches!(
        &e.kind,
        HirExprKind::IntrinsicCall {
            kind: IntrinsicFnKind::Null,
            args,
        } if args.first().and_then(|o| o.as_ref()).is_none()
    )
}

pub(super) fn hir_expr_has_vector_subscript(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::ArraySection { base, subscripts } => {
            subscripts
                .iter()
                .any(|s| matches!(s, HirSubscript::Vector(_)))
                || hir_expr_has_vector_subscript(base)
        }
        HirExprKind::Field { base, .. }
        | HirExprKind::ArrayIndex { base, .. }
        | HirExprKind::Substring { base, .. } => hir_expr_has_vector_subscript(base),
        _ => false,
    }
}

pub(super) fn expr_has_paren_in_designator(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Paren(_) => true,
        ExprKind::Member { base, .. }
        | ExprKind::CallOrIndex { base, .. }
        | ExprKind::Substring { base, .. } => expr_has_paren_in_designator(base),
        _ => false,
    }
}

pub(super) fn hir_expr_is_lvalue_designator(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Local(_) | HirExprKind::Global(_) => true,
        HirExprKind::Call {
            ret_is_pointer: true,
            ..
        } => true,
        HirExprKind::Field { base, .. }
        | HirExprKind::ArrayIndex { base, .. }
        | HirExprKind::ArraySection { base, .. }
        | HirExprKind::Substring { base, .. } => hir_expr_is_lvalue_designator(base),
        _ => false,
    }
}

pub(super) fn is_intrinsic_binary_op(op: &BinaryOp, lhs: BaseType, rhs: BaseType) -> bool {
    match op {
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Power => {
            lhs.is_numeric() && rhs.is_numeric()
        }
        BinaryOp::Concat => lhs.is_character() && rhs.is_character(),
        BinaryOp::Eq | BinaryOp::Ne => {
            (lhs.is_numeric() && rhs.is_numeric()) || (lhs.is_character() && rhs.is_character())
        }
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            (lhs.is_numeric() && !lhs.is_complex() && rhs.is_numeric() && !rhs.is_complex())
                || (lhs.is_character() && rhs.is_character())
        }
        BinaryOp::And | BinaryOp::Or | BinaryOp::Eqv | BinaryOp::Neqv => {
            lhs.is_logical() && rhs.is_logical()
        }
        BinaryOp::Defined(_) => false,
    }
}

pub(super) fn consume_hir_budget(expr: &HirExpr, budget: &mut usize) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    match &expr.kind {
        HirExprKind::Const(_) | HirExprKind::Local(_) | HirExprKind::Global(_) => true,
        HirExprKind::ProcRef(callee) => match callee {
            HirCallee::ProcPtr(e) => consume_hir_budget(e, budget),
            _ => true,
        },
        HirExprKind::ArrayIndex { base, indices } => {
            consume_hir_budget(base, budget)
                && indices.iter().all(|i| consume_hir_budget(i, budget))
        }
        HirExprKind::ArraySection { base, subscripts } => {
            consume_hir_budget(base, budget)
                && subscripts.iter().all(|s| match s {
                    HirSubscript::Scalar(e) | HirSubscript::Vector(e) => {
                        consume_hir_budget(e, budget)
                    }
                    HirSubscript::Triplet { start, end, stride } => {
                        start
                            .as_deref()
                            .is_none_or(|e| consume_hir_budget(e, budget))
                            && end.as_deref().is_none_or(|e| consume_hir_budget(e, budget))
                            && stride
                                .as_deref()
                                .is_none_or(|e| consume_hir_budget(e, budget))
                    }
                })
        }
        HirExprKind::Substring { base, start, end } => {
            consume_hir_budget(base, budget)
                && start
                    .as_deref()
                    .is_none_or(|e| consume_hir_budget(e, budget))
                && end.as_deref().is_none_or(|e| consume_hir_budget(e, budget))
        }
        HirExprKind::Field { base, .. }
        | HirExprKind::Cast { expr: base, .. }
        | HirExprKind::Unary { expr: base, .. } => consume_hir_budget(base, budget),
        HirExprKind::Binary { lhs, rhs, .. } | HirExprKind::ComplexCtor { re: lhs, im: rhs } => {
            consume_hir_budget(lhs, budget) && consume_hir_budget(rhs, budget)
        }
        HirExprKind::StructCtor { fields, .. } => {
            fields.iter().all(|f| consume_hir_budget(f, budget))
        }
        HirExprKind::ArrayCtor { items, char_len } => {
            char_len
                .as_deref()
                .is_none_or(|e| consume_hir_budget(e, budget))
                && consume_hir_ac_items_budget(items, budget)
        }
        HirExprKind::Call { callee, args, .. } => {
            let c_ok = match callee {
                HirCallee::ProcPtr(e) => consume_hir_budget(e, budget),
                _ => true,
            };
            c_ok && args.iter().all(|a| match a {
                HirCallArg::Expr { expr: e, .. } => consume_hir_budget(e, budget),
                HirCallArg::Absent { .. } => true,
            })
        }
        HirExprKind::IntrinsicCall { args, .. } => args
            .iter()
            .all(|a| a.as_ref().is_none_or(|e| consume_hir_budget(e, budget))),
    }
}

pub(super) fn consume_hir_ac_items_budget(items: &[HirArrayCtorItem], budget: &mut usize) -> bool {
    for it in items {
        match it {
            HirArrayCtorItem::Expr(e) => {
                if !consume_hir_budget(e, budget) {
                    return false;
                }
            }
            HirArrayCtorItem::ImpliedDo {
                items: inner,
                start,
                end,
                step,
                ..
            } => {
                if !consume_hir_budget(start, budget)
                    || !consume_hir_budget(end, budget)
                    || step
                        .as_ref()
                        .is_some_and(|e| !consume_hir_budget(e, budget))
                    || !consume_hir_ac_items_budget(inner, budget)
                {
                    return false;
                }
            }
        }
    }
    true
}

pub(super) fn remap_hir_expr_locals(expr: &mut HirExpr, remap: &BTreeMap<LocalId, LocalId>) {
    match &mut expr.kind {
        HirExprKind::Const(_) | HirExprKind::Global(_) => {}
        HirExprKind::Local(lid) => {
            if let Some(&nlid) = remap.get(lid) {
                *lid = nlid;
            }
        }
        HirExprKind::ProcRef(callee) => {
            if let HirCallee::ProcPtr(e) = callee {
                remap_hir_expr_locals(e, remap);
            }
        }
        HirExprKind::ArrayIndex { base, indices } => {
            remap_hir_expr_locals(base, remap);
            for i in indices {
                remap_hir_expr_locals(i, remap);
            }
        }
        HirExprKind::ArraySection { base, subscripts } => {
            remap_hir_expr_locals(base, remap);
            for s in subscripts {
                match s {
                    HirSubscript::Scalar(e) | HirSubscript::Vector(e) => {
                        remap_hir_expr_locals(e, remap);
                    }
                    HirSubscript::Triplet { start, end, stride } => {
                        if let Some(e) = start {
                            remap_hir_expr_locals(e, remap);
                        }
                        if let Some(e) = end {
                            remap_hir_expr_locals(e, remap);
                        }
                        if let Some(e) = stride {
                            remap_hir_expr_locals(e, remap);
                        }
                    }
                }
            }
        }
        HirExprKind::Substring { base, start, end } => {
            remap_hir_expr_locals(base, remap);
            if let Some(e) = start {
                remap_hir_expr_locals(e, remap);
            }
            if let Some(e) = end {
                remap_hir_expr_locals(e, remap);
            }
        }
        HirExprKind::Field { base, .. }
        | HirExprKind::Cast { expr: base, .. }
        | HirExprKind::Unary { expr: base, .. } => remap_hir_expr_locals(base, remap),
        HirExprKind::Binary { lhs, rhs, .. } | HirExprKind::ComplexCtor { re: lhs, im: rhs } => {
            remap_hir_expr_locals(lhs, remap);
            remap_hir_expr_locals(rhs, remap);
        }
        HirExprKind::StructCtor { fields, .. } => {
            for f in fields {
                remap_hir_expr_locals(f, remap);
            }
        }
        HirExprKind::ArrayCtor { items, char_len } => {
            if let Some(e) = char_len {
                remap_hir_expr_locals(e, remap);
            }
            remap_hir_ac_items_locals(items, remap);
        }
        HirExprKind::Call { callee, args, .. } => {
            if let HirCallee::ProcPtr(e) = callee {
                remap_hir_expr_locals(e, remap);
            }
            for a in args {
                if let HirCallArg::Expr { expr: e, .. } = a {
                    remap_hir_expr_locals(e, remap);
                }
            }
        }
        HirExprKind::IntrinsicCall { args, .. } => {
            for a in args.iter_mut().flatten() {
                remap_hir_expr_locals(a, remap);
            }
        }
    }
}

pub(super) fn remap_hir_ac_items_locals(
    items: &mut [HirArrayCtorItem],
    remap: &BTreeMap<LocalId, LocalId>,
) {
    for it in items {
        match it {
            HirArrayCtorItem::Expr(e) => remap_hir_expr_locals(e, remap),
            HirArrayCtorItem::ImpliedDo {
                items: inner,
                start,
                end,
                step,
                ..
            } => {
                remap_hir_expr_locals(start, remap);
                remap_hir_expr_locals(end, remap);
                if let Some(e) = step {
                    remap_hir_expr_locals(e, remap);
                }
                remap_hir_ac_items_locals(inner, remap);
            }
        }
    }
}

pub(super) fn make_char_spaces(n: usize, span: Span) -> HirExpr {
    let ty = FType::scalar(BaseType::Character(CharLen::Const(n)));
    if n <= 256 {
        HirExpr::new(
            ty,
            HirExprKind::Const(ConstVal::Char(alloc::vec![b' '; n])),
            span,
        )
    } else {
        HirExpr::new(
            ty,
            HirExprKind::IntrinsicCall {
                kind: IntrinsicFnKind::Repeat,
                args: alloc::vec![
                    Some(HirExpr::new(
                        FType::scalar(BaseType::Character(CharLen::Const(1))),
                        HirExprKind::Const(ConstVal::Char(alloc::vec![b' '])),
                        span,
                    )),
                    Some(HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(n as i64, 4)),
                        span,
                    )),
                ],
            },
            span,
        )
    }
}

pub(super) fn resize_char_expr(expr: HirExpr, target_len: usize, span: Span) -> HirExpr {
    let target_base = BaseType::Character(CharLen::Const(target_len));
    if expr.ty.base == target_base {
        return expr;
    }
    if let HirExprKind::Const(ConstVal::Char(ref bytes)) = expr.kind
        && (bytes.len() >= target_len || target_len <= 256)
    {
        let HirExprKind::Const(ConstVal::Char(mut bytes)) = expr.kind else {
            unreachable!()
        };
        if bytes.len() > target_len {
            bytes.truncate(target_len);
        } else if bytes.len() < target_len {
            bytes.resize(target_len, b' ');
        }
        return HirExpr::new(
            FType::scalar(target_base),
            HirExprKind::Const(ConstVal::Char(bytes)),
            span,
        );
    }
    if target_len == 0 {
        return HirExpr::new(
            FType::scalar(target_base),
            HirExprKind::Substring {
                base: Box::new(expr),
                start: Some(Box::new(HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(1, 4)),
                    span,
                ))),
                end: Some(Box::new(HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                ))),
            },
            span,
        );
    }
    let padded = match expr.ty.base {
        BaseType::Character(CharLen::Const(cur)) if cur >= target_len => expr,
        BaseType::Character(CharLen::Const(cur)) => {
            let pad = make_char_spaces(target_len - cur, span);
            return HirExpr::new(
                FType::scalar(target_base),
                HirExprKind::Binary {
                    op: BinaryOp::Concat,
                    lhs: Box::new(expr),
                    rhs: Box::new(pad),
                },
                span,
            );
        }
        _ => {
            let pad = make_char_spaces(target_len, span);
            HirExpr::new(
                FType::scalar(BaseType::Character(CharLen::Dynamic)),
                HirExprKind::Binary {
                    op: BinaryOp::Concat,
                    lhs: Box::new(expr),
                    rhs: Box::new(pad),
                },
                span,
            )
        }
    };
    HirExpr::new(
        FType::scalar(target_base),
        HirExprKind::Substring {
            base: Box::new(padded),
            start: Some(Box::new(HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(1, 4)),
                span,
            ))),
            end: Some(Box::new(HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(target_len as i64, 4)),
                span,
            ))),
        },
        span,
    )
}

pub(super) fn infer_hir_ac_char_len(items: &[HirArrayCtorItem]) -> Option<CharLen> {
    let mut acc: Option<CharLen> = None;
    for it in items {
        let cur = match it {
            HirArrayCtorItem::Expr(e) => match e.ty.base {
                BaseType::Character(cl) => Some(cl),
                _ => None,
            },
            HirArrayCtorItem::ImpliedDo { items: inner, .. } => infer_hir_ac_char_len(inner),
        };
        if let Some(cl) = cur {
            acc = Some(match (acc, cl) {
                (None, c) => c,
                (Some(CharLen::Const(a)), CharLen::Const(b)) => CharLen::Const(a.max(b)),
                _ => CharLen::Dynamic,
            });
        }
    }
    acc
}

pub(super) fn substitute_hir_expr(
    expr: &HirExpr,
    subst: &[HirExpr],
    locals: &mut Vec<HirLocal>,
    next_anon_id: &mut u32,
    budget: &mut usize,
) -> Option<HirExpr> {
    let mut used = false;
    substitute_hir_expr_inner(
        expr,
        subst,
        &BTreeMap::new(),
        locals,
        next_anon_id,
        budget,
        &mut used,
    )
}

pub(super) fn substitute_hir_expr_inner(
    expr: &HirExpr,
    subst: &[HirExpr],
    local_remap: &BTreeMap<LocalId, LocalId>,
    locals: &mut Vec<HirLocal>,
    next_anon_id: &mut u32,
    budget: &mut usize,
    used_param: &mut bool,
) -> Option<HirExpr> {
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    let sp = expr.span;
    let mut ty = expr.ty.clone();
    let kind = match &expr.kind {
        HirExprKind::Const(_) | HirExprKind::Global(_) => expr.kind.clone(),
        HirExprKind::Local(lid) => {
            if lid.0 >= STMT_FN_PARAM_BASE {
                let rep = subst.get((lid.0 - STMT_FN_PARAM_BASE) as usize)?;
                if !consume_hir_budget(rep, budget) {
                    return None;
                }
                *used_param = true;
                return Some(rep.clone());
            }
            if let Some(&nlid) = local_remap.get(lid) {
                HirExprKind::Local(nlid)
            } else {
                HirExprKind::Local(*lid)
            }
        }
        HirExprKind::ProcRef(callee) => {
            let nc = match callee {
                HirCallee::ProcPtr(e) => HirCallee::ProcPtr(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                other => other.clone(),
            };
            HirExprKind::ProcRef(nc)
        }
        HirExprKind::ArrayIndex { base, indices } => {
            let nb = Box::new(substitute_hir_expr_inner(
                base,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            let mut ni = Vec::with_capacity(indices.len());
            for i in indices {
                ni.push(substitute_hir_expr_inner(
                    i,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?);
            }
            HirExprKind::ArrayIndex {
                base: nb,
                indices: ni,
            }
        }
        HirExprKind::ArraySection { base, subscripts } => {
            let nb = Box::new(substitute_hir_expr_inner(
                base,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            let mut ns = Vec::with_capacity(subscripts.len());
            for s in subscripts {
                let nsub = match s {
                    HirSubscript::Scalar(e) => HirSubscript::Scalar(substitute_hir_expr_inner(
                        e,
                        subst,
                        local_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?),
                    HirSubscript::Vector(e) => HirSubscript::Vector(substitute_hir_expr_inner(
                        e,
                        subst,
                        local_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?),
                    HirSubscript::Triplet { start, end, stride } => HirSubscript::Triplet {
                        start: match start {
                            Some(e) => Some(Box::new(substitute_hir_expr_inner(
                                e,
                                subst,
                                local_remap,
                                locals,
                                next_anon_id,
                                budget,
                                used_param,
                            )?)),
                            None => None,
                        },
                        end: match end {
                            Some(e) => Some(Box::new(substitute_hir_expr_inner(
                                e,
                                subst,
                                local_remap,
                                locals,
                                next_anon_id,
                                budget,
                                used_param,
                            )?)),
                            None => None,
                        },
                        stride: match stride {
                            Some(e) => Some(Box::new(substitute_hir_expr_inner(
                                e,
                                subst,
                                local_remap,
                                locals,
                                next_anon_id,
                                budget,
                                used_param,
                            )?)),
                            None => None,
                        },
                    },
                };
                ns.push(nsub);
            }
            HirExprKind::ArraySection {
                base: nb,
                subscripts: ns,
            }
        }
        HirExprKind::Substring { base, start, end } => {
            let nb = Box::new(substitute_hir_expr_inner(
                base,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            let ns = match start {
                Some(e) => Some(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                None => None,
            };
            let ne = match end {
                Some(e) => Some(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                None => None,
            };
            if nb.ty.base.is_character() {
                ty.base = BaseType::Character(infer_substring_len(
                    &nb.ty.base,
                    ns.as_deref(),
                    ne.as_deref(),
                ));
            }
            HirExprKind::Substring {
                base: nb,
                start: ns,
                end: ne,
            }
        }
        HirExprKind::Field {
            base,
            derived_id,
            field_idx,
        } => HirExprKind::Field {
            base: Box::new(substitute_hir_expr_inner(
                base,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
            derived_id: *derived_id,
            field_idx: *field_idx,
        },
        HirExprKind::Cast {
            expr: inner,
            target_base,
        } => HirExprKind::Cast {
            expr: Box::new(substitute_hir_expr_inner(
                inner,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
            target_base: *target_base,
        },
        HirExprKind::Unary { op, expr: inner } => HirExprKind::Unary {
            op: op.clone(),
            expr: Box::new(substitute_hir_expr_inner(
                inner,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
        },
        HirExprKind::Binary { op, lhs, rhs } => {
            let nl = Box::new(substitute_hir_expr_inner(
                lhs,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            let nr = Box::new(substitute_hir_expr_inner(
                rhs,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            if *op == BinaryOp::Concat && nl.ty.base.is_character() && nr.ty.base.is_character() {
                let cl = match (nl.ty.base, nr.ty.base) {
                    (
                        BaseType::Character(CharLen::Const(a)),
                        BaseType::Character(CharLen::Const(b)),
                    ) => a
                        .checked_add(b)
                        .filter(|&n| n <= super::super::MAX_CONST_CHAR_LEN)
                        .map_or(CharLen::Dynamic, CharLen::Const),
                    _ => CharLen::Dynamic,
                };
                ty.base = BaseType::Character(cl);
            }
            HirExprKind::Binary {
                op: op.clone(),
                lhs: nl,
                rhs: nr,
            }
        }
        HirExprKind::ComplexCtor { re, im } => HirExprKind::ComplexCtor {
            re: Box::new(substitute_hir_expr_inner(
                re,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
            im: Box::new(substitute_hir_expr_inner(
                im,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
        },
        HirExprKind::StructCtor { derived_id, fields } => {
            let mut nf = Vec::with_capacity(fields.len());
            for f in fields {
                nf.push(substitute_hir_expr_inner(
                    f,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?);
            }
            HirExprKind::StructCtor {
                derived_id: *derived_id,
                fields: nf,
            }
        }
        HirExprKind::ArrayCtor { items, char_len } => {
            let nitems = substitute_hir_ac_items(
                items,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?;
            let ncl = match char_len {
                Some(e) => Some(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                None => None,
            };
            if matches!(
                ty.base,
                BaseType::Character(CharLen::Assumed | CharLen::Dynamic)
            ) && ncl.is_none()
                && let Some(cl) = infer_hir_ac_char_len(&nitems)
            {
                ty.base = BaseType::Character(cl);
            }
            HirExprKind::ArrayCtor {
                items: nitems,
                char_len: ncl,
            }
        }
        HirExprKind::Call {
            callee,
            args,
            is_elemental,
            ret_is_pointer,
            ret_is_allocatable,
        } => {
            let nc = match callee {
                HirCallee::ProcPtr(e) => HirCallee::ProcPtr(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                other => other.clone(),
            };
            let mut na = Vec::with_capacity(args.len());
            for a in args {
                let narg = match a {
                    HirCallArg::Expr {
                        expr: e,
                        pass_by_value,
                        is_value,
                        may_write,
                        force_copy,
                        pass_as_descriptor,
                        is_proc_arg,
                        pass_char_len,
                        formal_is_opt_non_ap,
                        formal_is_pointer,
                        formal_is_assumed_rank,
                        formal_rank,
                    } => {
                        let mut arg_used = false;
                        let ne = substitute_hir_expr_inner(
                            e,
                            subst,
                            local_remap,
                            locals,
                            next_anon_id,
                            budget,
                            &mut arg_used,
                        )?;
                        *used_param |= arg_used;
                        HirCallArg::Expr {
                            expr: ne,
                            pass_by_value: *pass_by_value,
                            is_value: *is_value,
                            may_write: if arg_used { false } else { *may_write },
                            force_copy: if arg_used { true } else { *force_copy },
                            pass_as_descriptor: *pass_as_descriptor,
                            is_proc_arg: *is_proc_arg,
                            pass_char_len: *pass_char_len,
                            formal_is_opt_non_ap: *formal_is_opt_non_ap,
                            formal_is_pointer: *formal_is_pointer,
                            formal_is_assumed_rank: *formal_is_assumed_rank,
                            formal_rank: *formal_rank,
                        }
                    }
                    HirCallArg::Absent { .. } => a.clone(),
                };
                na.push(narg);
            }
            HirExprKind::Call {
                callee: nc,
                args: na,
                is_elemental: *is_elemental,
                ret_is_pointer: *ret_is_pointer,
                ret_is_allocatable: *ret_is_allocatable,
            }
        }
        HirExprKind::IntrinsicCall { kind, args } => {
            let mut na = Vec::with_capacity(args.len());
            for a in args {
                na.push(match a {
                    Some(e) => Some(substitute_hir_expr_inner(
                        e,
                        subst,
                        local_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?),
                    None => None,
                });
            }
            if ty.base.is_character() {
                match kind {
                    IntrinsicFnKind::Adjustl
                    | IntrinsicFnKind::Adjustr
                    | IntrinsicFnKind::Cshift
                    | IntrinsicFnKind::Eoshift
                    | IntrinsicFnKind::Pack
                    | IntrinsicFnKind::Unpack
                    | IntrinsicFnKind::Reshape
                    | IntrinsicFnKind::Spread
                    | IntrinsicFnKind::Transpose => {
                        if let Some(Some(a0)) = na.first()
                            && a0.ty.base.is_character()
                        {
                            ty.base = a0.ty.base;
                        }
                    }
                    IntrinsicFnKind::Merge => {
                        if let (Some(Some(a0)), Some(Some(a1))) = (na.first(), na.get(1))
                            && a0.ty.base.is_character()
                            && a1.ty.base.is_character()
                        {
                            let cl = match (a0.ty.base, a1.ty.base) {
                                (
                                    BaseType::Character(CharLen::Const(x)),
                                    BaseType::Character(CharLen::Const(y)),
                                ) if x == y => CharLen::Const(x),
                                _ => CharLen::Dynamic,
                            };
                            ty.base = BaseType::Character(cl);
                        }
                    }
                    IntrinsicFnKind::Repeat => {
                        if let (Some(Some(a0)), Some(Some(a1))) = (na.first(), na.get(1))
                            && a0.ty.base.is_character()
                        {
                            let cl = match (a0.ty.base, &a1.kind) {
                                (
                                    BaseType::Character(CharLen::Const(x)),
                                    HirExprKind::Const(ConstVal::Int(n, _)),
                                ) => (x as i128)
                                    .checked_mul((*n).max(0) as i128)
                                    .filter(|&r| r <= super::super::MAX_CONST_CHAR_LEN as i128)
                                    .map_or(CharLen::Dynamic, |r| CharLen::Const(r as usize)),
                                _ => CharLen::Dynamic,
                            };
                            ty.base = BaseType::Character(cl);
                        }
                    }
                    IntrinsicFnKind::Transfer => {
                        if let Some(Some(mold)) = na.get(1)
                            && mold.ty.base.is_character()
                        {
                            ty.base = mold.ty.base;
                        }
                    }
                    _ => {}
                }
            }
            HirExprKind::IntrinsicCall {
                kind: *kind,
                args: na,
            }
        }
    };
    Some(HirExpr::new(ty, kind, sp))
}

pub(super) fn substitute_hir_ac_items(
    items: &[HirArrayCtorItem],
    subst: &[HirExpr],
    local_remap: &BTreeMap<LocalId, LocalId>,
    locals: &mut Vec<HirLocal>,
    next_anon_id: &mut u32,
    budget: &mut usize,
    used_param: &mut bool,
) -> Option<Vec<HirArrayCtorItem>> {
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let nit = match it {
            HirArrayCtorItem::Expr(e) => HirArrayCtorItem::Expr(substitute_hir_expr_inner(
                e,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
            HirArrayCtorItem::ImpliedDo {
                items: inner,
                var,
                start,
                end,
                step,
            } => {
                let ns = substitute_hir_expr_inner(
                    start,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?;
                let ne = substitute_hir_expr_inner(
                    end,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?;
                let nst = match step {
                    Some(e) => Some(substitute_hir_expr_inner(
                        e,
                        subst,
                        local_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?),
                    None => None,
                };
                let old_ty = locals[var.0 as usize].ty.clone();
                let uid = *next_anon_id;
                *next_anon_id += 1;
                let new_var = LocalId(locals.len() as u32);
                locals.push(HirLocal {
                    id: new_var,
                    name: format!("__sf_do_{uid}"),
                    ty: old_ty,
                    storage: LocalStorage::Stack,
                    is_allocatable: false,
                    is_pointer: false,
                    is_block_scoped: true,
                    dim_exprs: Vec::new(),
                    char_len_expr: None,
                    init_expr: None,
                });
                let mut inner_remap = local_remap.clone();
                inner_remap.insert(*var, new_var);
                HirArrayCtorItem::ImpliedDo {
                    items: substitute_hir_ac_items(
                        inner,
                        subst,
                        &inner_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?,
                    var: new_var,
                    start: ns,
                    end: ne,
                    step: nst,
                }
            }
        };
        out.push(nit);
    }
    Some(out)
}
